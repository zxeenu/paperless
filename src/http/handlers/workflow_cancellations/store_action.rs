use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use super::cancel;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct CancellationRequest {
    /// Why the workflow is being stopped. Its creator and signatories are told.
    #[validate(required, max_length(1000))]
    pub reason: String,
}

/// Cancels a running workflow someone else started, as an administrator.
#[post(
    path = "/workflows/{document_workflow}/cancellation",
    group = Web,
    body = CancellationRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
    Valid(input): Valid<CancellationRequest>,
) -> laravel::Result<HttpResponse> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::cancel, &workflow).await?;

    let reason = input.reason.trim().to_string();
    if reason.is_empty() {
        laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, "Give a reason for cancelling.");
    }

    cancel(workflow.id, &user, reason).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info("The workflow is cancelled. Its creator and signatories were told."),
        )
        .back())
}
