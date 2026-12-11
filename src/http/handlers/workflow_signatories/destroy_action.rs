use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::{Bound, Params};
use laravel::validation::Valid;
use route_macros::delete;

use super::remove;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct RemoveSignatoryRequest {
    /// Why they're being removed. They and the workflow's creator are told.
    #[validate(required, max_length(1000))]
    pub reason: String,
}

/// Removes a signatory who hasn't decided from a running workflow.
#[delete(
    path = "/workflows/{document_workflow}/signatories/{participant}",
    group = Web,
    body = RemoveSignatoryRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
    Params((_, participant_id)): Params<(String, uuid::Uuid)>,
    Valid(input): Valid<RemoveSignatoryRequest>,
) -> laravel::Result<HttpResponse> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::change_signatories, &workflow)
        .await?;

    let reason = input.reason.trim().to_string();
    if reason.is_empty() {
        laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, "Give a reason for removing them.");
    }

    remove(workflow.id, &user, participant_id, reason).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info("Signatory removed. They and the creator were told."),
        )
        .back())
}
