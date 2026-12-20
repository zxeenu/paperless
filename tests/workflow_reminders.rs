// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::jobs::SendSignatureReminders;
use app::models::{
    ConfigKey, Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField,
    DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowReminder, DynamicTenantConfig,
    NotificationChannel, NotificationDelivery, NotificationType, PermissionName, Tenant, TenantUser, User,
    UserSignatureDocument, WorkflowStatus,
};
use app::testing::grant;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

struct Setup {
    tenant: Tenant,
    owner: User,
    document: Document,
    /// Both sign in level 1.
    first: User,
    second: User,
    /// Signs in level 2.
    last: User,
}

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn save_signature(tenant: &Tenant, user: &User) -> laravel::Result<()> {
    let image = Document::factory()
        .for_tenant(tenant.id)
        .state(|document, _| {
            document
                .kind(DocumentKind::Signature)
                .sha256(Some("signature-hash".to_string()))
        })
        .create()
        .await?;
    UserSignatureDocument::factory()
        .for_(UserSignatureDocument::document, &image)
        .for_(UserSignatureDocument::user, user)
        .create()
        .await?;

    Ok(())
}

async fn setup() -> laravel::Result<Setup> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    app::testing::without_identity_confirmation(tenant.id, &owner).await?;
    let (first, second, last) = (
        member_of(&tenant).await?,
        member_of(&tenant).await?,
        member_of(&tenant).await?,
    );
    for user in [&first, &second, &last] {
        save_signature(&tenant, user).await?;
    }
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;

    Ok(Setup {
        tenant,
        owner,
        document,
        first,
        second,
        last,
    })
}

fn create(app: &Application, setup: &Setup, levels: Value) -> TestRequest {
    app.post(format!("/documents/{}/workflows", setup.document.id))
        .header("Host", &setup.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&setup.owner)
        .json(json!({ "name": "Q3 contract", "levels": levels }))
}

/// A started workflow: `first` and `second` in level 1 with `level_one` days to sign, `last` in
/// level 2 with `level_two`.
async fn started(
    app: &Application,
    setup: &Setup,
    level_one: Value,
    level_two: Value,
) -> laravel::Result<DocumentWorkflow> {
    create(
        app,
        setup,
        json!([
            { "name": "Review", "user_ids": [setup.first.id, setup.second.id], "sla_days": level_one },
            { "name": "Sign-off", "user_ids": [setup.last.id], "sla_days": level_two },
        ]),
    )
    .await
    .assert_ok();
    let workflow = DocumentWorkflow::query()
        .filter(DocumentWorkflow::original_document_id.eq(setup.document.id))
        .first()
        .await?
        .expect("the workflow was created");

    for participant in participants(&workflow).await? {
        DocumentWorkflowField::factory()
            .for_(DocumentWorkflowField::document_workflow_participant, &participant)
            .create()
            .await?;
    }
    app.post(format!("/workflows/{}/start", workflow.id))
        .header("Host", &setup.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&setup.owner)
        .await
        .assert_ok();

    Ok(workflow)
}

async fn participants(workflow: &DocumentWorkflow) -> laravel::Result<Vec<DocumentWorkflowParticipant>> {
    let level_ids = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(workflow.id))
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids))
        .get()
        .await
}

async fn reminder_of(workflow: &DocumentWorkflow, user: &User) -> laravel::Result<Option<DocumentWorkflowReminder>> {
    let participant = participants(workflow)
        .await?
        .into_iter()
        .find(|participant| participant.user_id == user.id)
        .expect("a participant");

    DocumentWorkflowReminder::query()
        .filter(DocumentWorkflowReminder::document_workflow_participant_id.eq(participant.id))
        .order_by(DocumentWorkflowReminder::created_at.desc())
        .first()
        .await
}

async fn reminded(user: &User) -> laravel::Result<u64> {
    NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id)
                & NotificationDelivery::r#type.eq(NotificationType::SignatureReminder)
                & NotificationDelivery::channel.eq(NotificationChannel::InApp),
        )
        .count()
        .await
}

fn decide(app: &Application, setup: &Setup, workflow: &DocumentWorkflow, user: &User, body: Value) -> TestRequest {
    app.post(format!("/workflows/{}/decision", workflow.id))
        .header("Host", &setup.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
        .json(body)
}

#[laravel::test]
async fn each_levels_time_to_sign_is_kept_within_the_organizations_limit(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    DynamicTenantConfig::set(setup.tenant.id, ConfigKey::WorkflowMaxSlaDays, json!(2), setup.owner.id).await?;

    for refused in [json!(5), json!(0)] {
        create(
            &app,
            &setup,
            json!([{ "name": "Review", "user_ids": [setup.first.id], "sla_days": refused }]),
        )
        .await
        .assert_status(422)
        .assert_invalid(&["levels.0.sla_days"]);
    }

    create(
        &app,
        &setup,
        json!([
            { "name": "Review", "user_ids": [setup.first.id], "sla_days": 2 },
            { "name": "Sign-off", "user_ids": [setup.last.id], "sla_days": null },
        ]),
    )
    .await
    .assert_ok();
    let workflow = DocumentWorkflow::query()
        .filter(DocumentWorkflow::original_document_id.eq(setup.document.id))
        .first()
        .await?
        .expect("the workflow was created");
    let slas: Vec<_> = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .pluck(DocumentWorkflowLevel::sla_days)
        .await?;
    assert_eq!(slas, [Some(2), None]);

    // The documents page gives the builder the limit.
    app.get("/documents")
        .header("Host", &setup.tenant.domain)
        .acting_as(&setup.owner)
        .await
        .assert_inertia()
        .equals("max_sla_days", 2);

    // The limit is a whole number of days, 0 for none.
    let manager = member_of(&setup.tenant).await?;
    grant(setup.tenant.id, &manager, PermissionName::ManageOrganization).await?;
    for refused in [json!(400), json!(2.5), json!(-1)] {
        app.put("/organization/configs/workflows.max_sla_days")
            .header("Host", &setup.tenant.domain)
            .acting_as(&manager)
            .json(json!({ "value": refused }))
            .await
            .assert_status(422)
            .assert_invalid(&["value"]);
    }

    Ok(())
}

#[laravel::test]
async fn signatories_still_to_decide_are_reminded_half_way_through_their_levels_time(
    app: Application,
) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(1)).await?;

    // Level 2 isn't active yet, so only level 1 is reminded, after a day.
    assert!(reminder_of(&workflow, &setup.last).await?.is_none());
    app.travel(23.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await? + reminded(&setup.second).await?, 0);

    // Deciding takes them off the list.
    decide(&app, &setup, &workflow, &setup.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    assert!(
        reminder_of(&workflow, &setup.first)
            .await?
            .unwrap()
            .cancelled_at
            .is_some()
    );

    app.travel(2.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await?, 0);
    assert_eq!(reminded(&setup.second).await?, 1);
    assert!(reminder_of(&workflow, &setup.second).await?.unwrap().sent_at.is_some());

    // Sent once.
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.second).await?, 1);

    // Level 2's day starts when it activates: reminded after twelve hours.
    decide(&app, &setup, &workflow, &setup.second, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    app.travel(11.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.last).await?, 0);
    app.travel(2.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.last).await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_level_without_a_time_to_sign_sends_no_reminders(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, Value::Null, Value::Null).await?;

    assert!(reminder_of(&workflow, &setup.first).await?.is_none());
    app.travel(30.days());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_rejection_cancels_every_reminder(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(2)).await?;

    decide(
        &app,
        &setup,
        &workflow,
        &setup.second,
        json!({ "decision": "reject", "reason": "Wrong totals" }),
    )
    .await
    .assert_ok();

    assert!(
        reminder_of(&workflow, &setup.first)
            .await?
            .unwrap()
            .cancelled_at
            .is_some()
    );
    app.travel(3.days());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await?, 0);

    Ok(())
}

#[laravel::test]
async fn reminders_wait_while_a_recall_is_decided_and_are_dropped_once_the_workflow_ends(
    app: Application,
) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(2)).await?;
    let id = workflow.id;
    let status = |status: WorkflowStatus| async move {
        DocumentWorkflow::find_or_fail(id)
            .await?
            .versioned_update()
            .status(status)
            .await
    };

    status(WorkflowStatus::RecallPending).await?;
    app.travel(25.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await?, 0);
    assert!(reminder_of(&workflow, &setup.first).await?.unwrap().sent_at.is_none());

    // The recall was refused: the reminder goes out late.
    status(WorkflowStatus::Pending).await?;
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await?, 1);

    // However the workflow ended, a reminder still due is checked and dropped.
    status(WorkflowStatus::Cancelled).await?;
    let second = reminder_of(&workflow, &setup.second).await?.unwrap();
    DocumentWorkflowReminder::query()
        .filter(DocumentWorkflowReminder::id.eq(second.id))
        .update()
        .sent_at(None::<laravel::time::Timestamp>)
        .await?;
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert!(
        reminder_of(&workflow, &setup.second)
            .await?
            .unwrap()
            .cancelled_at
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn someone_added_to_the_active_level_gets_its_whole_time_from_then(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(2)).await?;
    let admin = member_of(&setup.tenant).await?;
    grant(setup.tenant.id, &admin, PermissionName::ChangeOngoingSignatories).await?;
    grant(setup.tenant.id, &admin, PermissionName::ViewAnyWorkflow).await?;
    let newcomer = member_of(&setup.tenant).await?;

    app.travel(12.hours());
    app.post(format!("/workflows/{}/signatories", workflow.id))
        .header("Host", &setup.tenant.domain)
        .acting_as(&admin)
        .json(json!({ "level": 1, "user_id": newcomer.id }))
        .await
        .assert_redirect();

    // A day after they were added, not after the level started.
    app.travel(13.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&setup.first).await?, 1);
    assert_eq!(reminded(&newcomer).await?, 0);

    // Removed before then: they're not reminded.
    let participant = participants(&workflow)
        .await?
        .into_iter()
        .find(|participant| participant.user_id == newcomer.id)
        .expect("they were added");
    app.delete(format!("/workflows/{}/signatories/{}", workflow.id, participant.id))
        .header("Host", &setup.tenant.domain)
        .acting_as(&admin)
        .json(json!({ "reason": "Added by mistake." }))
        .await
        .assert_redirect();
    app.travel(1.days());
    app.job(SendSignatureReminders).await.assert_succeeded();
    assert_eq!(reminded(&newcomer).await?, 0);
    assert!(reminder_of(&workflow, &newcomer).await?.unwrap().cancelled_at.is_some());

    Ok(())
}

#[laravel::test]
async fn the_history_records_each_levels_time_to_sign_and_its_changes(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let levels = |days: Value| json!([{ "name": "Review", "user_ids": [setup.first.id], "sla_days": days }]);
    create(&app, &setup, levels(json!(3))).await.assert_ok();
    let workflow = DocumentWorkflow::query()
        .filter(DocumentWorkflow::original_document_id.eq(setup.document.id))
        .first()
        .await?
        .expect("the workflow was created");

    app.put(format!("/workflows/{}", workflow.id))
        .header("Host", &setup.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&setup.owner)
        .json(json!({ "name": "Q3 contract", "levels": levels(Value::Null) }))
        .await
        .assert_ok();

    let details = |action: &'static str| async move {
        Ok::<_, laravel::Error>(
            DocumentWorkflowAuditLog::query()
                .filter(
                    DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id)
                        & DocumentWorkflowAuditLog::action.eq(action),
                )
                .first()
                .await?
                .expect("the entry")
                .details(),
        )
    };
    assert!(
        details("workflow.created")
            .await?
            .contains(&"Review: 3 days to sign".to_string())
    );
    assert_eq!(
        details("workflow.updated").await?,
        ["Level 1: time to sign changed from 3 days to no limit"]
    );

    Ok(())
}

fn dashboard(app: &Application, setup: &Setup, user: &User) -> TestRequest {
    app.get("/dashboard")
        .header("Host", &setup.tenant.domain)
        .acting_as(user)
}

fn deadlines(app: &Application, setup: &Setup, user: &User, month: &str, page: u64) -> TestRequest {
    app.get(format!("/dashboard/deadlines?month={month}&page={page}"))
        .header("Host", &setup.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
}

/// The month `at` falls in, in the organization's timezone, as the calendar asks for it.
fn month_of(setup: &Setup, at: Timestamp) -> laravel::Result<String> {
    Ok(at.in_tz(&setup.tenant.timezone)?.date().first_of_month().to_string())
}

async fn participant_of(workflow: &DocumentWorkflow, user: &User) -> laravel::Result<DocumentWorkflowParticipant> {
    Ok(participants(workflow)
        .await?
        .into_iter()
        .find(|participant| participant.user_id == user.id)
        .expect("they sign in the workflow"))
}

#[laravel::test]
async fn the_dashboard_shows_the_deadlines_of_signatures_still_to_be_given(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(3)).await?;
    let deadline = reminder_of(&workflow, &setup.first)
        .await?
        .expect("level 1 has a time to sign")
        .deadline_at;
    let month = month_of(&setup, deadline)?;
    let next_month = month_of(&setup, deadline.in_tz("UTC")?.checked_add(40.days())?.timestamp())?;

    dashboard(&app, &setup, &setup.owner)
        .await
        .assert_inertia()
        .equals("has_deadlines", true);
    dashboard(&app, &setup, &setup.last)
        .await
        .assert_inertia()
        .equals("has_deadlines", false);

    // The owner waits on both of level 1; level 2 hasn't started, so it has no deadline yet.
    let response = deadlines(&app, &setup, &setup.owner, &month, 1).await;
    response.assert_ok();
    let body: Value = response.json();
    assert_eq!(body["deadlines"].as_array().map(Vec::len), Some(2));
    assert_eq!(body["deadlines"][0]["workflow_id"], json!(workflow.id));
    assert_eq!(body["deadlines"][0]["workflow_name"], json!("Q3 contract"));
    assert_eq!(body["deadlines"][0]["yours"], json!(false));
    assert_eq!(body["deadlines"][0]["deadline_at"], json!(deadline.to_string()));
    assert_eq!(body["last_page"], json!(1));
    let body: Value = deadlines(&app, &setup, &setup.owner, &next_month, 1).await.json();
    assert_eq!(body["deadlines"], json!([]));

    // A signatory sees their own deadline, not the others' they sign alongside.
    let body: Value = deadlines(&app, &setup, &setup.first, &month, 1).await.json();
    assert_eq!(body["deadlines"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["deadlines"][0]["signatory_name"], json!(setup.first.name));
    assert_eq!(body["deadlines"][0]["yours"], json!(true));
    let body: Value = deadlines(&app, &setup, &setup.last, &month, 1).await.json();
    assert_eq!(body["deadlines"], json!([]));

    // Once they've decided, it's gone from both.
    let first = participant_of(&workflow, &setup.first).await?;
    DocumentWorkflowReminder::cancel_for_participant(setup.tenant.id, first.id).await?;
    let body: Value = deadlines(&app, &setup, &setup.first, &month, 1).await.json();
    assert_eq!(body["deadlines"], json!([]));
    let body: Value = deadlines(&app, &setup, &setup.owner, &month, 1).await.json();
    assert_eq!(body["deadlines"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["deadlines"][0]["signatory_name"], json!(setup.second.name));

    Ok(())
}

#[laravel::test]
async fn a_months_deadlines_come_a_hundred_to_a_page_in_the_users_timezone(app: Application) -> laravel::Result<()> {
    let mut setup = setup().await?;
    setup.tenant.update().timezone("Indian/Maldives").await?;
    let workflow = started(&app, &setup, json!(2), json!(null)).await?;
    let second = participant_of(&workflow, &setup.second).await?;
    let remind = async |deadline_at: Timestamp| {
        create!(DocumentWorkflowReminder {
            tenant_id: setup.tenant.id,
            document_workflow_id: workflow.id,
            document_workflow_participant_id: second.id,
            due_at: deadline_at,
            deadline_at,
        })
        .await
    };

    // 01:00 on 1 February in the Maldives (UTC+5) is still 31 January in UTC.
    let first_of_february: Timestamp = "2027-01-31T20:00:00Z".parse()?;
    remind(first_of_february).await?;
    for minute in 0..100 {
        remind(first_of_february.checked_add((minute + 1).minutes())?).await?;
    }
    remind("2027-01-31T18:00:00Z".parse()?).await?;

    let body: Value = deadlines(&app, &setup, &setup.owner, "2027-02-01", 1).await.json();
    assert_eq!(body["deadlines"].as_array().map(Vec::len), Some(100));
    assert_eq!(
        body["deadlines"][0]["deadline_at"],
        json!(first_of_february.to_string())
    );
    assert_eq!(
        (body["current_page"].clone(), body["last_page"].clone()),
        (json!(1), json!(2))
    );

    // Any day of the month will do.
    let body: Value = deadlines(&app, &setup, &setup.owner, "2027-02-17", 2).await.json();
    assert_eq!(body["deadlines"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["current_page"], json!(2));

    // 23:00 on 31 January in the Maldives.
    let body: Value = deadlines(&app, &setup, &setup.owner, "2027-01-01", 1).await.json();
    assert_eq!(body["deadlines"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["deadlines"][0]["deadline_at"], json!("2027-01-31T18:00:00Z"));

    Ok(())
}

#[laravel::test]
async fn the_approvals_page_shows_each_waiting_signatorys_deadline(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(3)).await?;
    let deadline = reminder_of(&workflow, &setup.first)
        .await?
        .expect("level 1 has a time to sign")
        .deadline_at
        .to_string();
    let approvals = || {
        app.get(format!("/workflows/{}/approvals", workflow.id))
            .header("Host", &setup.tenant.domain)
            .acting_as(&setup.owner)
    };

    // Level 2 hasn't started, so its clock hasn't either.
    approvals()
        .await
        .assert_inertia()
        .equals("levels.0.approvers.0.deadline_at", deadline.clone())
        .equals("levels.0.approvers.1.deadline_at", deadline)
        .equals("levels.1.approvers.0.deadline_at", Value::Null);

    // Reminded half-way, then deciding: the deadline no longer applies to them.
    app.travel(25.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    decide(&app, &setup, &workflow, &setup.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    let reminder = reminder_of(&workflow, &setup.first).await?.expect("it was scheduled");
    assert!(reminder.sent_at.is_some() && reminder.cancelled_at.is_some());
    approvals()
        .await
        .assert_inertia()
        .equals("levels.0.approvers.0.deadline_at", Value::Null);

    Ok(())
}

#[laravel::test]
async fn workflow_lists_show_the_soonest_deadline_and_filter_the_overdue(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(3)).await?;
    let deadline = reminder_of(&workflow, &setup.first)
        .await?
        .expect("level 1 has a time to sign")
        .deadline_at;
    let admin = member_of(&setup.tenant).await?;
    grant(setup.tenant.id, &admin, PermissionName::ViewAnyWorkflow).await?;
    let list = |path: &str, user: &User| app.get(path).header("Host", &setup.tenant.domain).acting_as(user);

    list("/workflows", &setup.owner)
        .await
        .assert_inertia()
        .equals("workflows.0.deadline_at", deadline.to_string())
        .equals("overdue_count", 0);
    list("/workflows?overdue=true", &setup.owner)
        .await
        .assert_inertia()
        .has_count("workflows", 0);

    // Past level 1's two days, with one still to decide.
    decide(&app, &setup, &workflow, &setup.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    app.travel(49.hours());
    for path in ["/workflows?overdue=true", "/organization/workflows?overdue=true"] {
        list(
            path,
            if path.starts_with("/organization") {
                &admin
            } else {
                &setup.owner
            },
        )
        .await
        .assert_inertia()
        .equals("overdue_count", 1)
        .has_count("workflows", 1)
        .equals("workflows.0.id", workflow.id.to_string());
    }
    // Someone it doesn't involve has nothing overdue of their own.
    list("/workflows", &admin)
        .await
        .assert_inertia()
        .equals("overdue_count", 0);

    // Once the last of them decides, level 2's clock starts and nothing is overdue.
    decide(&app, &setup, &workflow, &setup.second, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    let level_two = reminder_of(&workflow, &setup.last)
        .await?
        .expect("level 2 has a time to sign")
        .deadline_at;
    list("/workflows", &setup.owner)
        .await
        .assert_inertia()
        .equals("workflows.0.deadline_at", level_two.to_string())
        .equals("overdue_count", 0);

    Ok(())
}

#[laravel::test]
async fn workflow_lists_sort_by_the_soonest_deadline(app: Application) -> laravel::Result<()> {
    let mut setup = setup().await?;
    // Started in this order, a minute apart, each on a document of its own.
    let mut started_ids = Vec::new();
    for level_one in [json!(3), json!(1), json!(null)] {
        setup.document = Document::factory()
            .for_tenant(setup.tenant.id)
            .uploaded_by(setup.owner.id)
            .create()
            .await?;
        started_ids.push(started(&app, &setup, level_one, json!(null)).await?.id.to_string());
        app.travel(1.minute());
    }
    let [three_days, one_day, no_deadline] = [0, 1, 2].map(|index| started_ids[index].clone());
    let admin = member_of(&setup.tenant).await?;
    grant(setup.tenant.id, &admin, PermissionName::ViewAnyWorkflow).await?;

    for (path, user) in [("/workflows", &setup.owner), ("/organization/workflows", &admin)] {
        app.get(path)
            .header("Host", &setup.tenant.domain)
            .acting_as(user)
            .await
            .assert_inertia()
            .equals("workflows.0.id", no_deadline.clone())
            .equals("workflows.1.id", one_day.clone())
            .equals("workflows.2.id", three_days.clone());

        // Soonest first; without a deadline last, on either database.
        app.get(format!("{path}?sort=deadline"))
            .header("Host", &setup.tenant.domain)
            .acting_as(user)
            .await
            .assert_inertia()
            .equals("filters.sort", "deadline")
            .equals("workflows.0.id", one_day.clone())
            .equals("workflows.1.id", three_days.clone())
            .equals("workflows.2.id", no_deadline.clone());
    }

    Ok(())
}

async fn history_of(workflow: &DocumentWorkflow, action: &str) -> laravel::Result<Vec<DocumentWorkflowAuditLog>> {
    DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowAuditLog::action.eq(action),
        )
        .order_by(DocumentWorkflowAuditLog::created_at.asc())
        .get()
        .await
}

#[laravel::test]
async fn reminders_and_passed_deadlines_go_in_the_workflows_history(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let workflow = started(&app, &setup, json!(2), json!(null)).await?;
    let deadline = reminder_of(&workflow, &setup.first)
        .await?
        .expect("level 1 has a time to sign")
        .deadline_at;

    // Half-way: both in level 1 are reminded, and the history says so, by Paperless.
    app.travel(25.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    let reminded = history_of(&workflow, "reminder.sent").await?;
    assert_eq!(reminded.len(), 2);
    assert!(reminded.iter().all(|entry| entry.actor().is_none()));
    let details = reminded[0].details();
    assert!(
        details
            .iter()
            .any(|line| line.contains(&setup.first.email) || line.contains(&setup.second.email))
    );
    assert!(details.contains(&"Level 1".to_string()));
    assert!(details.contains(&format!("Deadline {}", deadline.strftime("%Y-%m-%d %H:%M UTC"))));
    assert!(history_of(&workflow, "deadline.passed").await?.is_empty());

    // One decides in time; the other's deadline passes, recorded once however often the job runs.
    decide(&app, &setup, &workflow, &setup.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    app.travel(24.hours());
    app.job(SendSignatureReminders).await.assert_succeeded();
    app.job(SendSignatureReminders).await.assert_succeeded();
    let passed = history_of(&workflow, "deadline.passed").await?;
    assert_eq!(passed.len(), 1);
    assert!(
        passed[0]
            .details()
            .iter()
            .any(|line| line.contains(&setup.second.email))
    );
    assert!(
        reminder_of(&workflow, &setup.second)
            .await?
            .expect("scheduled")
            .deadline_passed_at
            .is_some()
    );

    // The approvals page shows both, as Paperless's.
    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &setup.tenant.domain)
        .acting_as(&setup.owner)
        .await
        .assert_inertia()
        .equals("history.0.action", "deadline.passed")
        .equals("history.0.actor_name", Value::Null);

    Ok(())
}
