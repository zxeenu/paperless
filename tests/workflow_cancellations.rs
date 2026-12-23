// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowRecall, NotificationDelivery,
    NotificationType, PermissionName, RecallApprovalPolicy, RecallApprovalScope, RecallStatus, Tenant, User,
    WorkflowLevelStatus, WorkflowStatus,
};
use app::testing::{grant, member_of, member_with, started_workflow};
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
    /// Holds `workflows.cancel_any`.
    admin: User,
}

async fn running_workflow() -> laravel::Result<Running> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    app::testing::without_identity_confirmation(tenant.id, &owner).await?;
    let signatory = member_of(&tenant).await?;
    let later = member_of(&tenant).await?;
    let admin = member_with(
        &tenant,
        &[PermissionName::CancelAnyWorkflow, PermissionName::ViewAnyWorkflow],
    )
    .await?;

    let workflow = started_workflow(&tenant, &owner, &[&signatory, &later]).await?;

    Ok(Running {
        tenant,
        workflow,
        owner,
        signatory,
        later,
        admin,
    })
}

fn cancel(app: &Application, running: &Running, user: &User, reason: &str) -> TestRequest {
    app.post(format!("/workflows/{}/cancellation", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(user)
        .json(json!({ "reason": reason }))
}

async fn reload(running: &Running) -> laravel::Result<DocumentWorkflow> {
    DocumentWorkflow::find_or_fail(running.workflow.id).await
}

async fn notified(user: &User) -> laravel::Result<bool> {
    NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id)
                & NotificationDelivery::r#type.eq(NotificationType::WorkflowCancelled),
        )
        .exists()
        .await
}

#[laravel::test]
async fn an_admin_cancels_a_running_workflow_and_everyone_involved_is_told(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    cancel(&app, &running, &running.admin, "  The wrong contract was sent.  ")
        .header("Accept", "text/html")
        .await
        .assert_redirect();

    let workflow = reload(&running).await?;
    assert_eq!(workflow.status, WorkflowStatus::Cancelled);
    assert_eq!(workflow.cancelled_by_user_id, Some(running.admin.id));
    assert_eq!(
        workflow.cancellation_reason.as_deref(),
        Some("The wrong contract was sent.")
    );
    assert!(workflow.cancelled_at.is_some() && workflow.completed_at.is_some());

    // The level that never started is skipped; the one it stopped at keeps its place.
    let levels = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?;
    assert_eq!(levels[0].status, WorkflowLevelStatus::Active);
    assert_eq!(levels[1].status, WorkflowLevelStatus::Skipped);

    assert_eq!(
        DocumentWorkflowAuditLog::query()
            .filter(
                DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id)
                    & DocumentWorkflowAuditLog::action.eq("workflow.cancelled"),
            )
            .count()
            .await?,
        1
    );
    for person in [&running.owner, &running.signatory, &running.later] {
        assert!(notified(person).await?);
    }
    assert!(!notified(&running.admin).await?);

    // Nothing more happens to it, and the approvals page says who stopped it and why.
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.signatory)
        .json(json!({ "decision": "approve" }))
        .await
        .assert_conflict();
    cancel(&app, &running, &running.admin, "Again.").await.assert_conflict();
    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .await
        .assert_inertia()
        .equals("workflow.cancellation.reason", "The wrong contract was sent.")
        .equals("workflow.cancellation.cancelled_by.name", running.admin.name.as_str())
        .equals("workflow.can.cancel", false);

    Ok(())
}

#[laravel::test]
async fn only_admins_cancel_and_never_their_own_workflow(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    // The creator recalls instead, even holding the permission.
    grant(running.tenant.id, &running.owner, PermissionName::CancelAnyWorkflow).await?;
    cancel(&app, &running, &running.owner, "Mine.").await.assert_forbidden();
    cancel(&app, &running, &running.signatory, "Not mine.")
        .await
        .assert_forbidden();
    cancel(&app, &running, &running.admin, "   ")
        .await
        .assert_unprocessable()
        .assert_invalid(&["reason"]);
    assert_eq!(reload(&running).await?.status, WorkflowStatus::Pending);

    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.admin)
        .await
        .assert_inertia()
        .equals("workflow.can.cancel", true);

    Ok(())
}

#[laravel::test]
async fn cancelling_closes_a_recall_request_waiting_on_it(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    RecallApprovalPolicy::set(running.tenant.id, RecallApprovalScope::Everyone, &[], running.owner.id).await?;
    grant(running.tenant.id, &running.admin, PermissionName::DecideRecalls).await?;

    app.post(format!("/workflows/{}/recalls", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .json(json!({ "reason": "Terms changed." }))
        .await
        .assert_redirect();
    assert_eq!(reload(&running).await?.status, WorkflowStatus::RecallPending);

    cancel(&app, &running, &running.admin, "Superseded.")
        .await
        .assert_redirect();

    assert_eq!(reload(&running).await?.status, WorkflowStatus::Cancelled);
    let recall = DocumentWorkflowRecall::query()
        .filter(DocumentWorkflowRecall::document_workflow_id.eq(running.workflow.id))
        .first_or_fail()
        .await?;
    assert_eq!(recall.status, RecallStatus::Cancelled);

    Ok(())
}

#[laravel::test]
async fn finished_workflows_and_drafts_cant_be_cancelled(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;

    for status in [
        WorkflowStatus::Approved,
        WorkflowStatus::Rejected,
        WorkflowStatus::Recalled,
        WorkflowStatus::Draft,
    ] {
        reload(&running).await?.versioned_update().status(status).await?;
        cancel(&app, &running, &running.admin, "Too late.")
            .await
            .assert_conflict();
    }

    Ok(())
}

#[laravel::test]
async fn cancelling_needs_two_factor_sign_in(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let mut admin = running.admin.clone();
    app::two_factor::turn_off(&mut admin).await?;

    cancel(&app, &running, &admin, "Stop.").await.assert_forbidden();
    assert_eq!(reload(&running).await?.status, WorkflowStatus::Pending);

    Ok(())
}
