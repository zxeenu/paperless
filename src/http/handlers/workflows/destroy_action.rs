use laravel::auth::{Authenticated, Authorizable};
use laravel::db::{self, sqlx::types::uuid};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{
    AuditActorType, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowPolicy, User, WorkflowAction,
};

/// Discards a draft that was never started, so its document is free for another workflow: its
/// creator, or anyone allowed to discard any draft.
///
/// The draft is soft-deleted rather than removed, keeping its audit trail.
#[delete(
    path = "/workflows/{document_workflow}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<HttpResponse> {
    user.authorize(DocumentWorkflowPolicy::discard, &workflow).await?;

    discard(workflow.id, &user).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("workflows.theDraftWasDiscarded", workflow = workflow.name)),
        )
        .back())
}

pub(crate) async fn discard(workflow_id: uuid::Uuid, actor: &User) -> laravel::Result<()> {
    db::transaction(async |_| {
        // Locked and checked again, so a start that got in first wins and this answers 409.
        // Re-read under a lock; the id is of a workflow the route already checked is this organization's.
        let workflow = DocumentWorkflow::unscoped()
            .filter(DocumentWorkflow::id.eq(workflow_id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

        workflow.ensure_allows(WorkflowAction::Discard)?;

        let updated = workflow
            .versioned_update()
            .deleted_at(Some(laravel::now()))
            .deleted_by_user_id(Some(actor.id))
            .await?;
        laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

        create!(DocumentWorkflowAuditLog {
            document_workflow_id: workflow.id,
            tenant_id: workflow.tenant_id,
            actor_type: AuditActorType::User,
            user_id: Some(actor.id),
            action: "workflow.discarded",
        })
        .await?;

        Ok(())
    })
    .await
}
