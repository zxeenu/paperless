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
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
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
