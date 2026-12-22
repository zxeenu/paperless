// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::events::notifications::InboxNotificationArrived;
use app::events::workflows::WorkflowApproved;
use app::models::{
    ConfigKey, Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField,
    DocumentWorkflowFieldValue, DocumentWorkflowLevel, DocumentWorkflowParticipant, DynamicTenantConfig, Language,
    ParticipantStatus, Tenant, TenantAlias, TenantUser, User, UserAlias, UserSignatureDocument, WorkflowFieldType,
    WorkflowLevelStatus, WorkflowStatus,
};
use laravel::broadcast;
use laravel::event;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::json;

struct Running {
    tenant: Tenant,
    workflow: DocumentWorkflow,
    /// Both sign in level 1, which is active.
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

async fn save_signature(tenant: &Tenant, user: &User) -> laravel::Result<UserSignatureDocument> {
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
        .await
}

async fn signatory(level: &DocumentWorkflowLevel, user: &User) -> laravel::Result<()> {
    let participant = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, level)
        .for_(DocumentWorkflowParticipant::user, user)
        .create()
        .await?;

    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .create()
        .await?;

    Ok(())
}

async fn running_workflow() -> laravel::Result<Running> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    app::testing::without_identity_confirmation(tenant.id, &owner).await?;
    let (first, second, last) = (
        member_of(&tenant).await?,
        member_of(&tenant).await?,
        member_of(&tenant).await?,
    );

    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &owner)
        .state(|workflow, _| workflow.name("Q3 contract").max_level(2i16))
        .create()
        .await?;

    let level_one = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .active()
        .create()
        .await?;
    let level_two = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .level(2)
        .create()
        .await?;

    signatory(&level_one, &first).await?;
    signatory(&level_one, &second).await?;
    signatory(&level_two, &last).await?;

    for user in [&first, &second, &last] {
        save_signature(&tenant, user).await?;
    }

    Ok(Running {
        tenant,
        workflow,
        first,
        second,
        last,
    })
}

fn decide(app: &Application, running: &Running, user: &User, body: serde_json::Value) -> TestRequest {
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
        .json(body)
}

async fn participant(running: &Running, user: &User) -> laravel::Result<DocumentWorkflowParticipant> {
    let level_ids = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    Ok(DocumentWorkflowParticipant::query()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::user_id.eq(user.id),
        )
        .first()
        .await?
        .expect("a participant"))
}

async fn levels(running: &Running) -> laravel::Result<Vec<DocumentWorkflowLevel>> {
    DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await
}

#[laravel::test]
async fn approving_signs_with_the_saved_signature_and_waits_for_the_rest_of_the_level(
    app: Application,
) -> laravel::Result<()> {
    let running = running_workflow().await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok()
        .assert_json_path_where("status", |status: String| status == "pending")
        .assert_json_path_where("message.message", |message: String| {
            message == "Your approval is recorded."
        });

    let approved = participant(&running, &running.first).await?;
    assert_eq!(approved.status, ParticipantStatus::Approved);
    assert!(approved.decision_at.is_some());
    assert!(approved.user_signature_document_id.is_some());
    assert_eq!(approved.user_signature_sha256.as_deref(), Some("signature-hash"));

    let levels = levels(&running).await?;
    assert_eq!(levels[0].status, WorkflowLevelStatus::Active);
    assert_eq!(levels[1].status, WorkflowLevelStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn the_last_approval_in_a_level_activates_the_next(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let running = running_workflow().await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    decide(&app, &running, &running.second, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    let workflow = DocumentWorkflow::find_or_fail(running.workflow.id).await?;
    assert_eq!(workflow.status, WorkflowStatus::Pending);
    assert_eq!(workflow.current_level, Some(2));
    assert_eq!(workflow.version, 2);

    let levels = levels(&running).await?;
    assert_eq!(levels[0].status, WorkflowLevelStatus::Approved);
    assert!(levels[0].completed_at.is_some());
    assert_eq!(levels[1].status, WorkflowLevelStatus::Active);

    let channel = format!("presence-users.{}", running.last.id);
    broadcasts.assert_broadcasted_where::<InboxNotificationArrived>(|event| {
        event.channels == [channel.as_str()] && event.payload["notification"]["title"] == "Your signature is needed"
    });

    Ok(())
}

#[laravel::test]
async fn approving_the_last_level_approves_the_workflow(app: Application) -> laravel::Result<()> {
    let events = event::fake().only::<WorkflowApproved>();
    let running = running_workflow().await?;

    for user in [&running.first, &running.second, &running.last] {
        decide(&app, &running, user, json!({ "decision": "approve" }))
            .await
            .assert_ok();
    }

    let workflow = DocumentWorkflow::find_or_fail(running.workflow.id).await?;
    assert_eq!(workflow.status, WorkflowStatus::Approved);
    assert_eq!(workflow.current_level, None);
    assert!(workflow.completed_at.is_some());
    assert_eq!(workflow.version, 3);

    let actions = DocumentWorkflowAuditLog::query()
        .filter(DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id))
        .pluck(DocumentWorkflowAuditLog::action)
        .await?;
    assert_eq!(
        actions
            .iter()
            .filter(|action| *action == "participant.approved")
            .count(),
        3
    );
    assert!(actions.contains(&"level.activated".to_string()));
    assert!(actions.contains(&"workflow.approved".to_string()));

    // Its signed copy is made next, off the request.
    events.assert_dispatched_where::<WorkflowApproved>(|event| event.workflow_id == workflow.id);

    Ok(())
}

#[laravel::test]
async fn rejecting_needs_a_reason_and_ends_the_workflow(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    decide(
        &app,
        &running,
        &running.first,
        json!({ "decision": "reject", "reason": "  " }),
    )
    .await
    .assert_status(422)
    .assert_invalid_messages(&[("reason", "Give a reason for rejecting.")]);
    decide(&app, &running, &running.first, json!({ "decision": "reject" }))
        .await
        .assert_invalid(&["reason"]);

    decide(
        &app,
        &running,
        &running.first,
        json!({ "decision": "reject", "reason": "Wrong totals on page 2." }),
    )
    .await
    .assert_ok()
    .assert_json_path_where("status", |status: String| status == "rejected");

    let rejected = participant(&running, &running.first).await?;
    assert_eq!(rejected.status, ParticipantStatus::Rejected);
    assert_eq!(rejected.rejection_reason.as_deref(), Some("Wrong totals on page 2."));

    let workflow = DocumentWorkflow::find_or_fail(running.workflow.id).await?;
    assert_eq!(workflow.status, WorkflowStatus::Rejected);
    assert_eq!(workflow.current_level, Some(1));

    // The level where it stopped stays as it was, and the later ones are never asked.
    let levels: Vec<(i16, WorkflowLevelStatus)> = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?
        .into_iter()
        .map(|level| (level.level, level.status))
        .collect();
    assert_eq!(
        levels,
        [(1, WorkflowLevelStatus::Active), (2, WorkflowLevelStatus::Skipped)]
    );

    // Nobody else can decide once it's rejected.
    decide(&app, &running, &running.second, json!({ "decision": "approve" }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn approving_without_a_saved_signature_is_refused(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    UserSignatureDocument::query()
        .filter(UserSignatureDocument::user_id.eq(running.first.id))
        .update()
        .deleted_at(Some(laravel::now()))
        .await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_status(422);

    assert_eq!(
        participant(&running, &running.first).await?.status,
        ParticipantStatus::Pending
    );

    Ok(())
}

#[laravel::test]
async fn only_signatories_in_the_active_level_decide_and_only_once(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let bystander = member_of(&running.tenant).await?;

    decide(&app, &running, &running.last, json!({ "decision": "approve" }))
        .await
        .assert_forbidden();
    decide(&app, &running, &bystander, json!({ "decision": "approve" }))
        .await
        .assert_forbidden();

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn deciding_while_impersonating_is_refused(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let impersonator = member_of(&running.tenant).await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .with_session(json!({ "impersonator_id": impersonator.id, "impersonated_tenant_id": running.tenant.id }))
        .await
        .assert_forbidden();

    assert_eq!(
        participant(&running, &running.first).await?.status,
        ParticipantStatus::Pending
    );

    Ok(())
}

#[laravel::test]
async fn signatories_review_the_document_with_their_boxes(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("s3").unwrap();
    let running = running_workflow().await?;
    let bystander = member_of(&running.tenant).await?;

    let review = |user: &User| {
        app.get(format!("/workflows/{}/review", running.workflow.id))
            .header("Host", &running.tenant.domain)
            .acting_as(user)
    };

    review(&running.first)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workflows/Review")
        .equals("workflow.name", "Q3 contract")
        .equals("participation.level", 1)
        .equals("participation.can_decide", true)
        .equals("electronic_signature.fields.0.type", "signature");

    // Later levels can look, but not decide yet.
    review(&running.last)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("participation.can_decide", false);

    review(&bystander).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_review_shows_who_has_approved_and_who_approves_next(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("s3").unwrap();
    let running = running_workflow().await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    app.get(format!("/workflows/{}/review", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.last)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("levels", 2)
        .equals("levels.0.status", "active")
        .has_count("levels.0.approvers", 2)
        .equals("levels.0.approvers.0.user_id", running.first.id.to_string())
        .equals("levels.0.approvers.0.status", "approved")
        .equals("levels.0.approvers.1.user_id", running.second.id.to_string())
        .equals("levels.0.approvers.1.status", "pending")
        .equals("levels.1.status", "pending")
        .equals("levels.1.approvers.0.name", running.last.name.clone())
        .equals("levels.1.approvers.0.status", "pending");

    Ok(())
}

#[laravel::test]
async fn decisions_keep_who_made_them_as_they_were_called_then(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let (name, email) = (running.first.name.clone(), running.first.email.clone());

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    // Later an admin changes their details, and the organization is renamed.
    User::query()
        .filter(User::id.eq(running.first.id))
        .update()
        .name("Someone Else".to_string())
        .email("someone-else@example.com".to_string())
        .await?;
    Tenant::query()
        .filter(Tenant::id.eq(running.tenant.id))
        .update()
        .name("Renamed Ltd".to_string())
        .await?;

    let decided = participant(&running, &running.first).await?;
    assert_eq!(decided.decided_name.as_deref(), Some(name.as_str()));
    assert_eq!(decided.decided_email.as_deref(), Some(email.as_str()));

    let entry = DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(running.workflow.id)
                & DocumentWorkflowAuditLog::action.eq("participant.approved"),
        )
        .first()
        .await?
        .expect("the approval is in the history");
    assert_eq!(entry.actor(), Some((name.clone(), email.clone())));
    assert_eq!(entry.tenant_name.as_deref(), Some(running.tenant.name.as_str()));
    assert_eq!(entry.tenant_domain.as_deref(), Some(running.tenant.domain.as_str()));

    let page = app
        .get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.first)
        .await;
    let inertia = page.assert_inertia();
    let approvers = inertia.prop("levels.0.approvers").cloned().unwrap_or_default();
    assert!(
        approvers
            .as_array()
            .into_iter()
            .flatten()
            .any(|approver| approver["name"] == name.as_str() && approver["email"] == email.as_str())
    );
    let history = inertia.prop("history").cloned().unwrap_or_default();
    assert!(
        history
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["action"] == "participant.approved" && entry["actor_name"] == name.as_str())
    );

    Ok(())
}

#[laravel::test]
async fn a_decision_on_a_level_that_isnt_active_changes_nothing(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    // The workflow still points at level 1, but the level is no longer active: completing it
    // would move a level that isn't the one running.
    DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id) & DocumentWorkflowLevel::level.eq(1i16),
        )
        .update()
        .status(WorkflowLevelStatus::Pending)
        .await?;

    decide(&app, &running, &running.second, json!({ "decision": "approve" }))
        .await
        .assert_status(409);

    assert_eq!(
        participant(&running, &running.second).await?.status,
        ParticipantStatus::Pending
    );
    let levels = levels(&running).await?;
    assert_eq!(levels[0].status, WorkflowLevelStatus::Pending);
    assert_eq!(levels[1].status, WorkflowLevelStatus::Pending);
    assert_eq!(
        DocumentWorkflow::find_or_fail(running.workflow.id).await?.current_level,
        Some(1)
    );

    Ok(())
}

#[laravel::test]
async fn decisions_record_where_they_came_from(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let browser = "Mozilla/5.0 (X11; Linux x86_64) Firefox/133.0";

    for user in [&running.first, &running.second] {
        decide(&app, &running, user, json!({ "decision": "approve" }))
            .header("User-Agent", browser)
            .await
            .assert_ok();
    }

    let entries = DocumentWorkflowAuditLog::query()
        .filter(DocumentWorkflowAuditLog::document_workflow_id.eq(running.workflow.id))
        .get()
        .await?;
    let approvals: Vec<_> = entries
        .iter()
        .filter(|entry| entry.action == "participant.approved")
        .collect();
    assert_eq!(approvals.len(), 2);
    for approval in approvals {
        assert!(approval.ip_address.is_some());
        assert_eq!(approval.user_agent.as_deref(), Some(browser));
        assert!(approval.origin().is_some_and(|origin| origin.contains("Firefox/133.0")));
    }

    let history = app
        .get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.first)
        .await
        .assert_ok()
        .assert_inertia()
        .prop("history")
        .cloned()
        .unwrap_or_default();
    assert!(history.as_array().is_some_and(|entries| {
        entries
            .iter()
            .any(|entry| entry["action"] == "participant.approved" && entry["user_agent"] == browser)
    }));

    Ok(())
}

#[laravel::test]
async fn a_rejection_reason_keeps_its_line_breaks_and_nothing_else_invisible(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    decide(
        &app,
        &running,
        &running.first,
        json!({ "decision": "reject", "reason": "Totals are wrong.\r\n\r\n\r\nSee page\u{200B} 2\u{202E}, row 4.  " }),
    )
    .await
    .assert_ok();

    let rejected = participant(&running, &running.first).await?;
    assert_eq!(
        rejected.rejection_reason.as_deref(),
        Some("Totals are wrong.\n\nSee page 2, row 4.")
    );

    Ok(())
}

/// Adds a text box for `user` in the running workflow.
async fn text_box(running: &Running, user: &User, required: bool) -> laravel::Result<DocumentWorkflowField> {
    let participant = participant(running, user).await?;
    let factory = DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .on_page(2)
        .state(|field, _| field.r#type(WorkflowFieldType::Text));
    if required {
        factory.create().await
    } else {
        factory.optional().create().await
    }
}

#[laravel::test]
async fn approving_keeps_what_was_typed_into_each_text_box(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let reference = text_box(&running, &running.first, true).await?;
    let note = text_box(&running, &running.first, false).await?;
    let theirs = text_box(&running, &running.second, true).await?;

    // A required box left empty, someone else's box, or too much text: nothing is recorded.
    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_status(422)
        .assert_json_path_where("message", |message: String| {
            message == "Fill in every text box before signing."
        });
    decide(
        &app,
        &running,
        &running.first,
        json!({ "decision": "approve", "texts": [
            { "field_id": reference.id, "value": "PO-2291" },
            { "field_id": theirs.id, "value": "Not mine" },
        ] }),
    )
    .await
    .assert_status(422);
    decide(
        &app,
        &running,
        &running.first,
        json!({ "decision": "approve", "texts": [{ "field_id": reference.id, "value": "x".repeat(201) }] }),
    )
    .await
    .assert_status(422);
    assert_eq!(DocumentWorkflowFieldValue::query().count().await?, 0);
    assert_eq!(
        participant(&running, &running.first).await?.status,
        ParticipantStatus::Pending
    );

    // Kept as one clean line; the optional box may stay empty.
    decide(
        &app,
        &running,
        &running.first,
        json!({ "decision": "approve", "texts": [
            { "field_id": reference.id, "value": "  ޢަލީ\n PO-2291  " },
            { "field_id": note.id, "value": "   " },
        ] }),
    )
    .await
    .assert_ok();

    let values = DocumentWorkflowFieldValue::query().get().await?;
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].document_workflow_field_id, reference.id);
    assert_eq!(values[0].value, "ޢަލީ PO-2291");
    assert_eq!(values[0].tenant_id, running.tenant.id);

    let approved = DocumentWorkflowAuditLog::query()
        .filter(DocumentWorkflowAuditLog::action.eq("participant.approved"))
        .first_or_fail()
        .await?;
    assert!(approved.details().contains(&"Typed “ޢަލީ PO-2291” on page 2".to_string()));

    Ok(())
}

#[laravel::test]
async fn the_review_says_which_text_boxes_must_be_filled(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    text_box(&running, &running.first, true).await?;
    text_box(&running, &running.first, false).await?;

    app.get(format!("/workflows/{}/review", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.first)
        .await
        .assert_inertia()
        .satisfies("electronic_signature.fields", |fields: Vec<serde_json::Value>| {
            let texts: Vec<bool> = fields
                .iter()
                .filter(|field| field["type"] == "text")
                .map(|field| field["required"].as_bool().unwrap())
                .collect();
            texts.len() == 2 && texts.contains(&true) && texts.contains(&false)
        });

    Ok(())
}

#[laravel::test]
async fn signatories_need_a_name_in_the_audit_trails_language_to_decide(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    for (key, value) in [
        (ConfigKey::ExtraLanguages, json!(["dv"])),
        (ConfigKey::AuditTrailMode, json!("language")),
        (ConfigKey::AuditTrailLanguage, json!("dv")),
    ] {
        DynamicTenantConfig::set(running.tenant.id, key, value, running.first.id).await?;
    }
    // Created before the organization chose Dhivehi, so its trail stays English and needs no
    // Dhivehi names.
    decide(&app, &running, &running.second, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    // One created after it did.
    running
        .workflow
        .versioned_update()
        .audit_trail_languages(laravel::db::Json(vec!["dv".to_string()]))
        .await?;
    for decision in [
        json!({ "decision": "approve" }),
        json!({ "decision": "reject", "reason": "Wrong totals" }),
    ] {
        decide(&app, &running, &running.first, decision)
            .await
            .assert_status(409)
            .assert_json_path_where("message", |message: String| {
                message == "Add your name in Dhivehi under Settings → Profile first: this organization's signed copies record it."
            });
    }
    assert_eq!(
        participant(&running, &running.first).await?.status,
        ParticipantStatus::Pending
    );
    // Going back to English later doesn't reach the workflow: it keeps the languages it was
    // created with.
    DynamicTenantConfig::set(
        running.tenant.id,
        ConfigKey::AuditTrailMode,
        json!("english"),
        running.first.id,
    )
    .await?;
    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_status(409);

    UserAlias::set(running.first.id, "dv", Some("އޭޑާ")).await?;
    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn decisions_and_their_history_keep_names_in_the_organizations_languages_as_they_were(
    app: Application,
) -> laravel::Result<()> {
    let running = running_workflow().await?;
    Language::factory()
        .state(|language, _| language.code("ar".to_string()).name("Arabic".to_string()))
        .create()
        .await?;
    // The organization uses Dhivehi only, so a name in Arabic isn't kept.
    DynamicTenantConfig::set(
        running.tenant.id,
        ConfigKey::ExtraLanguages,
        json!(["dv"]),
        running.first.id,
    )
    .await?;
    UserAlias::set(running.first.id, "dv", Some("އޭޑާ")).await?;
    UserAlias::set(running.first.id, "ar", Some("آدا")).await?;
    TenantAlias::set(running.tenant.id, "dv", Some("އެކްމީ")).await?;

    decide(&app, &running, &running.first, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    // Renamed afterwards: the history keeps what they were.
    UserAlias::set(running.first.id, "dv", Some("އެލިސް")).await?;
    TenantAlias::set(running.tenant.id, "dv", None).await?;

    let decided = participant(&running, &running.first).await?;
    assert_eq!(decided.decided_aliases, Some(json!({ "dv": "އޭޑާ" })));

    let entry = DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(running.workflow.id)
                & DocumentWorkflowAuditLog::action.eq("participant.approved"),
        )
        .first()
        .await?
        .expect("the approval is in the history");
    assert_eq!(entry.actor_aliases, Some(json!({ "dv": "އޭޑާ" })));
    assert_eq!(entry.tenant_aliases, Some(json!({ "dv": "އެކްމީ" })));
    assert_eq!(entry.impersonator_aliases, None);

    // Someone with no names in the organization's languages gets none recorded.
    decide(&app, &running, &running.second, json!({ "decision": "approve" }))
        .await
        .assert_ok();
    assert_eq!(participant(&running, &running.second).await?.decided_aliases, None);

    Ok(())
}
