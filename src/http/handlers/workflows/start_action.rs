use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::routing::Bound;
use route_macros::post;
use serde::Serialize;

use super::readiness::{describe_missing_boxes, signatories_without_boxes};
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, User, WorkflowStatus};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct StartWorkflowResponse {
    pub id: uuid::Uuid,
    pub status: WorkflowStatus,
}

/// Starts a draft workflow once every signatory has a signature box.
///
/// Placeholder: it checks the draft is ready and tells the user so, but doesn't send it to
/// signatories yet, so the workflow stays a draft.
#[post(
    path = "/workflows/{document_workflow}/start",
    group = Web,
    responses(200),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Json<StartWorkflowResponse>> {
    laravel::abort_if(workflow.status != WorkflowStatus::Draft, 409)?;

    if let Some(names) = signatories_without_boxes(&[workflow.id]).await?.remove(&workflow.id) {
        laravel::abort!(422, "{}", describe_missing_boxes(&names));
    }

    Message::info("Every signatory has a signature box. Sending workflows to signatories isn't available yet.")
        .title("Ready to start")
        .send_to(user.id)
        .await?;

    Ok(Json(StartWorkflowResponse {
        id: workflow.id,
        status: workflow.status,
    }))
}
