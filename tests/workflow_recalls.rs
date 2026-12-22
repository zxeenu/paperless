// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowRecall, NotificationDelivery, NotificationType, PermissionName, RecallApprovalMember,
    RecallApprovalPolicy, RecallApprovalScope, RecallStatus, Tenant, TenantUser, User, WorkflowLevelStatus,
    WorkflowStatus,
};
use app::testing::grant;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::json;

struct Running {
    tenant: Tenant,
    workflow: DocumentWorkflow,
    owner: User,
    /// Signs in level 1, which is active.
    signatory: User,
    /// Signs in level 2.
    later: User,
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

async fn running_workflow() -> laravel::Result<Running> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    app::testing::without_identity_confirmation(tenant.id, &owner).await?;
    let signatory = member_of(&tenant).await?;
    let later = member_of(&tenant).await?;

    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &owner)
        .state(|workflow, _| workflow.name("Q3 contract").max_level(2i16))
        .create()
        .await?;

    for (level, user) in [(1, &signatory), (2, &later)] {
        let factory = DocumentWorkflowLevel::factory()
            .for_(DocumentWorkflowLevel::document_workflow, &workflow)
            .level(level);
        let level = if level == 1 { factory.active() } else { factory }.create().await?;

        DocumentWorkflowParticipant::factory()
            .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
            .for_(DocumentWorkflowParticipant::user, user)
            .create()
            .await?;
    }

    Ok(Running {
        tenant,
        workflow,
        owner,
        signatory,
        later,
    })
}

fn update_recall_policy(app: &Application, tenant: &Tenant, user: &User, body: serde_json::Value) -> TestRequest {
    app.put("/organization/recall-policy")
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
        .json(body)
}

fn recall(app: &Application, running: &Running, user: &User, reason: &str) -> TestRequest {
    app.post(format!("/workflows/{}/recalls", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(user)
        .json(json!({ "reason": reason }))
}

fn decide_recall(
    app: &Application,
    running: &Running,
    recall_id: impl ToString,
    user: &User,
    decision: &str,
) -> TestRequest {
    app.put(format!("/workflow-recalls/{}", recall_id.to_string()))
        .header("Host", &running.tenant.domain)
        .acting_as(user)
        .json(json!({ "decision": decision, "comment": "Checked with legal." }))
}

async fn reload(running: &Running) -> laravel::Result<DocumentWorkflow> {
    DocumentWorkflow::find_or_fail(running.workflow.id).await
}

async fn only_recall(running: &Running) -> laravel::Result<DocumentWorkflowRecall> {
    let mut recalls = DocumentWorkflowRecall::query()
        .filter(DocumentWorkflowRecall::document_workflow_id.eq(running.workflow.id))
        .get()
        .await?;
    assert_eq!(recalls.len(), 1);

    Ok(recalls.remove(0))
}

async fn notified(user: &User, r#type: NotificationType) -> laravel::Result<bool> {
    NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::r#type.eq(r#type))
        .exists()
        .await
}

async fn audited(running: &Running, action: &str) -> laravel::Result<u64> {
    DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(running.workflow.id)
                & DocumentWorkflowAuditLog::action.eq(action),
        )
        .count()
        .await
}

/// Turns approval on for everyone and returns someone who may decide.
async fn require_approval(running: &Running) -> laravel::Result<User> {
    RecallApprovalPolicy::set(running.tenant.id, RecallApprovalScope::Everyone, &[], running.owner.id).await?;
    let decider = member_of(&running.tenant).await?;
    grant(running.tenant.id, &decider, PermissionName::DecideRecalls).await?;

    Ok(decider)
}

#[laravel::test]
async fn the_creator_recalls_straight_away_without_an_approval_policy(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    recall(&app, &running, &running.owner, "The terms changed.")
        .await
        .assert_redirect();

    let workflow = reload(&running).await?;
    assert_eq!(workflow.status, WorkflowStatus::Recalled);
    assert_eq!(workflow.recalled_by_user_id, Some(running.owner.id));
    assert!(workflow.recalled_at.is_some());
    assert_eq!(workflow.current_level, Some(1));

    let made = only_recall(&running).await?;
    assert_eq!(made.status, RecallStatus::Approved);
    assert_eq!(made.reason.as_deref(), Some("The terms changed."));
    assert_eq!(audited(&running, "workflow.recalled").await?, 1);

    // The level that never started is skipped, and every signatory is told.
    let statuses: Vec<_> = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?
        .into_iter()
        .map(|level| level.status)
        .collect();
    assert_eq!(statuses, [WorkflowLevelStatus::Active, WorkflowLevelStatus::Skipped]);
    assert!(notified(&running.signatory, NotificationType::WorkflowRecalled).await?);
    assert!(notified(&running.later, NotificationType::WorkflowRecalled).await?);

    // Nothing more can be decided or recalled.
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&running.signatory)
        .json(json!({ "decision": "approve" }))
        .await
        .assert_status(409);
    recall(&app, &running, &running.owner, "Again.")
        .header("Accept", "application/json")
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn only_the_creator_recalls_and_only_with_a_reason(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    recall(&app, &running, &running.signatory, "Not mine.")
        .header("Accept", "application/json")
        .await
        .assert_forbidden();
    recall(&app, &running, &running.owner, "   ")
        .header("Accept", "application/json")
        .await
        .assert_status(422)
        .assert_invalid(&["reason"]);

    assert_eq!(reload(&running).await?.status, WorkflowStatus::Pending);
    assert_eq!(DocumentWorkflowRecall::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_approved_recall_request_recalls_the_workflow(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let decider = require_approval(&running).await?;

    recall(&app, &running, &running.owner, "Wrong counterparty.")
        .await
        .assert_redirect();

    let waiting = reload(&running).await?;
    assert_eq!(waiting.status, WorkflowStatus::RecallPending);
    assert_eq!(waiting.previous_workflow_status, Some(WorkflowStatus::Pending));
    assert_eq!(waiting.previous_current_level, Some(1));
    assert!(notified(&decider, NotificationType::RecallRequested).await?);
    assert!(!notified(&running.signatory, NotificationType::WorkflowRecalled).await?);

    // Decisions pause while the request waits.
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&running.signatory)
        .json(json!({ "decision": "approve" }))
        .await
        .assert_status(409);

    // The decider can open the workflow and is offered the decision.
    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&decider)
        .await
        .assert_inertia()
        .equals("workflow.recall.status", "pending")
        .equals("workflow.can.decide_recall", true)
        .equals("workflow.can.withdraw_recall", false);

    let request = only_recall(&running).await?;
    decide_recall(&app, &running, request.id, &decider, "approve")
        .await
        .assert_redirect();

    let workflow = reload(&running).await?;
    assert_eq!(workflow.status, WorkflowStatus::Recalled);
    assert_eq!(workflow.recalled_by_user_id, Some(running.owner.id));
    assert_eq!(workflow.previous_workflow_status, None);

    let request = only_recall(&running).await?;
    assert_eq!(request.status, RecallStatus::Approved);
    assert_eq!(request.reviewed_by_user_id, Some(decider.id));
    assert_eq!(request.review_comment.as_deref(), Some("Checked with legal."));
    assert!(notified(&running.owner, NotificationType::RecallDecided).await?);
    assert!(notified(&running.signatory, NotificationType::WorkflowRecalled).await?);

    Ok(())
}

#[laravel::test]
async fn a_refused_or_withdrawn_request_puts_the_workflow_back(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let decider = require_approval(&running).await?;

    recall(&app, &running, &running.owner, "Maybe.").await.assert_redirect();
    let refused = only_recall(&running).await?;
    decide_recall(&app, &running, refused.id, &decider, "refuse")
        .await
        .assert_redirect();

    let workflow = reload(&running).await?;
    assert_eq!(workflow.status, WorkflowStatus::Pending);
    assert_eq!(workflow.current_level, Some(1));
    assert_eq!(workflow.previous_workflow_status, None);
    assert_eq!(
        DocumentWorkflowRecall::find_or_fail(refused.id).await?.status,
        RecallStatus::Rejected
    );
    assert!(notified(&running.owner, NotificationType::RecallDecided).await?);

    // Asked again, then withdrawn by the requester; nobody else may withdraw it.
    recall(&app, &running, &running.owner, "Actually yes.")
        .await
        .assert_redirect();
    let withdrawn = DocumentWorkflowRecall::query()
        .filter(DocumentWorkflowRecall::status.eq(RecallStatus::Pending))
        .first()
        .await?
        .expect("a pending request");
    let withdraw = |user: &User| {
        app.delete(format!("/workflow-recalls/{}", withdrawn.id))
            .header("Host", &running.tenant.domain)
            .header("Accept", "application/json")
            .acting_as(user)
    };
    withdraw(&decider).await.assert_forbidden();
    withdraw(&running.owner).await.assert_redirect();

    assert_eq!(reload(&running).await?.status, WorkflowStatus::Pending);
    assert_eq!(
        DocumentWorkflowRecall::find_or_fail(withdrawn.id).await?.status,
        RecallStatus::Cancelled
    );
    assert_eq!(audited(&running, "recall.withdrawn").await?, 1);

    // And the signatory can decide again.
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&running.signatory)
        .json(json!({ "decision": "reject", "reason": "No." }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn requesters_cannot_decide_their_own_recall(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    require_approval(&running).await?;
    grant(running.tenant.id, &running.owner, PermissionName::DecideRecalls).await?;

    recall(&app, &running, &running.owner, "Mine.").await.assert_redirect();
    let request = only_recall(&running).await?;

    decide_recall(&app, &running, request.id, &running.owner, "approve")
        .header("Accept", "application/json")
        .await
        .assert_forbidden();
    assert_eq!(reload(&running).await?.status, WorkflowStatus::RecallPending);

    Ok(())
}

#[laravel::test]
async fn without_anyone_to_decide_nothing_changes(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    RecallApprovalPolicy::set(running.tenant.id, RecallApprovalScope::Everyone, &[], running.owner.id).await?;

    let response = recall(&app, &running, &running.owner, "Please.").await;
    response.assert_redirect();

    assert_eq!(reload(&running).await?.status, WorkflowStatus::Pending);
    assert_eq!(DocumentWorkflowRecall::query().count().await?, 0);

    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .flash("message.type", "warning");

    Ok(())
}

#[laravel::test]
async fn only_selected_members_need_approval(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let other = running_workflow().await?;
    let selected = member_of(&running.tenant).await?;
    RecallApprovalPolicy::set(
        running.tenant.id,
        RecallApprovalScope::Selected,
        &[selected.id],
        running.owner.id,
    )
    .await?;

    // The owner isn't selected, so recalls straight away.
    recall(&app, &running, &running.owner, "Done.").await.assert_redirect();
    assert_eq!(reload(&running).await?.status, WorkflowStatus::Recalled);

    // Another organization's policy is its own.
    recall(&app, &other, &other.owner, "Done.").await.assert_redirect();
    assert_eq!(reload(&other).await?.status, WorkflowStatus::Recalled);

    assert!(RecallApprovalPolicy::requires_approval(running.tenant.id, selected.id).await?);
    assert!(!RecallApprovalPolicy::requires_approval(other.tenant.id, selected.id).await?);

    Ok(())
}

#[laravel::test]
async fn organization_managers_set_the_recall_policy(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;
    let outsider = User::factory().create().await?;
    grant(tenant.id, &manager, PermissionName::ManageOrganization).await?;

    let update = |user: &User, body: serde_json::Value| update_recall_policy(&app, &tenant, user, body);

    update(&member, json!({ "scope": "everyone", "user_ids": [] }))
        .await
        .assert_forbidden();
    // Refused before validation, so it doesn't tell whether the id is a member's.
    update(&member, json!({ "scope": "selected", "user_ids": [outsider.id] }))
        .await
        .assert_forbidden();
    update(&manager, json!({ "scope": "selected", "user_ids": [outsider.id] }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("user_ids", "Everyone chosen must be a member of the organization.")]);
    update(&manager, json!({ "scope": "selected", "user_ids": [] }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("user_ids", "Choose at least one member, or pick another option.")]);
    update(&manager, json!({ "scope": "selected", "user_ids": [member.id] }))
        .await
        .assert_redirect();

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("recall_approval.scope", "selected")
        .equals("recall_approval.user_ids", vec![member.id.to_string()])
        .equals("recall_approval.decider_count", 0_u64);

    // Other scopes keep the list, so switching back restores it.
    update(&manager, json!({ "scope": "off", "user_ids": [] }))
        .await
        .assert_redirect();
    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("recall_approval.scope", "off")
        .equals("recall_approval.user_ids", vec![member.id.to_string()]);

    Ok(())
}

#[laravel::test]
async fn members_who_leave_drop_out_of_the_recall_policy(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;
    grant(tenant.id, &manager, PermissionName::ManageOrganization).await?;
    let update = |body: serde_json::Value| update_recall_policy(&app, &tenant, &manager, body);

    update(json!({ "scope": "selected", "user_ids": [member.id] }))
        .await
        .assert_redirect();
    TenantUser::remove(tenant.id, member.id, manager.id).await?;
    assert_eq!(RecallApprovalMember::scoped(tenant.id).count().await?, 0);

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("recall_approval.user_ids", Vec::<String>::new());
    // A form loaded before they left still sends them; switching scope saves all the same.
    update(json!({ "scope": "off", "user_ids": [member.id] }))
        .await
        .assert_redirect();
    assert_eq!(RecallApprovalMember::scoped(tenant.id).count().await?, 0);

    Ok(())
}
