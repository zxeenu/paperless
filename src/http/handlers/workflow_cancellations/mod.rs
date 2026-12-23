//! Cancelling a running workflow, as an administrator: someone holding `workflows.cancel_any`
//! stops a workflow someone else started, with a reason. Its creator recalls it instead
//! (`workflow_recalls`), so the organization's recall approval still applies to them.
//!
//! Like recalls and decisions, it locks the workflow row first, so it can't cross a signatory's
//! decision or a recall being settled.

pub mod store_action;

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::StatusCode;
use serde_json::json;

use crate::http::handlers::workflows::approvals_page;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowRecall,
    DocumentWorkflowReminder, NotificationType, RecallStatus, User, WorkflowAction, WorkflowStatus,
};
use crate::notifications::{Notification, notify};

/// Ends the workflow as cancelled by `actor`. A recall request waiting on it is closed as
/// cancelled; levels that never started are skipped; earlier decisions stay.
pub async fn cancel(workflow_id: uuid::Uuid, actor: &User, reason: String) -> laravel::Result<()> {
    db::transaction(async |_| Box::pin(cancel_in_transaction(workflow_id, actor, reason.clone())).await).await
}

async fn cancel_in_transaction(workflow_id: uuid::Uuid, actor: &User, reason: String) -> laravel::Result<()> {
    let workflow = DocumentWorkflow::locked(workflow_id).await?;
    workflow.ensure_allows(WorkflowAction::Cancel)?;
    let now = laravel::now();

    DocumentWorkflowRecall::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowRecall::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowRecall::status.eq(RecallStatus::Pending),
        )
        .update()
        .status(RecallStatus::Cancelled)
        .completed_at(Some(now.clone()))
        .await?;

    DocumentWorkflowLevel::skip_after_current(&workflow).await?;

    let updated = workflow
        .versioned_update()
        .status(WorkflowStatus::Cancelled)
        .previous_workflow_status(None::<WorkflowStatus>)
        .previous_current_level(None::<i16>)
        .cancelled_at(Some(now.clone()))
        .cancelled_by_user_id(Some(actor.id))
        .cancellation_reason(Some(reason.clone()))
        .completed_at(Some(now))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;
    DocumentWorkflowReminder::cancel_for_workflow(&workflow).await?;

    DocumentWorkflowAuditLog::record(
        &workflow,
        actor,
        "workflow.cancelled",
        Some(json!({ "reason": reason })),
    )
    .await?;

    tell_everyone_involved(&workflow, actor, &reason).await
}

/// Tells the creator and every signatory, at any level, that it was cancelled and why.
async fn tell_everyone_involved(workflow: &DocumentWorkflow, actor: &User, reason: &str) -> laravel::Result<()> {
    let mut people = workflow.signatory_user_ids().await?;
    people.push(workflow.created_by_user_id);
    people.sort();
    people.dedup();
    people.retain(|id| *id != actor.id);

    notify(
        workflow.tenant_id,
        &people,
        Notification {
            r#type: NotificationType::WorkflowCancelled,
            title: crate::text!("notifications.workflowCancelled2"),
            body: crate::text!(
                "notifications.cancelledSoItNo",
                actor = actor.name,
                workflow = workflow.name,
                reason = reason
            ),
            path: Some(approvals_page::path(workflow)),
        },
    )
    .await
}
