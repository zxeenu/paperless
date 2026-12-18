use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::{Bound, Params};
use laravel::validation::Valid;
use route_macros::delete;

use super::{remove, replace};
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
    /// Who signs in their place, in the same level. Needed when they're the last one their level
    /// waits for, as a level is never finished by removing people.
    pub replacement_user_id: Option<uuid::Uuid>,
}

/// Removes a signatory who hasn't decided from a running workflow, putting someone else in their
/// place when a replacement is given.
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

    let message = match input.replacement_user_id {
        Some(replacement) => {
            replace(workflow.id, &user, participant_id, replacement, reason).await?;
            "Signatory replaced. Everyone affected was told; the new signatory can sign once their boxes are placed."
        }
        None => {
            remove(workflow.id, &user, participant_id, reason).await?;
            "Signatory removed. They and the creator were told."
        }
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
