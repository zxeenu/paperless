use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use super::add;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct AddSignatoryRequest {
    /// The level they join, which must not have finished.
    #[validate(required, min_value(1))]
    pub level: i16,
    #[validate(required)]
    pub user_id: uuid::Uuid,
}

/// Adds a member as a signatory to a level of a running workflow that hasn't finished.
#[post(
    path = "/workflows/{document_workflow}/signatories",
    group = Web,
    body = AddSignatoryRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
    Valid(input): Valid<AddSignatoryRequest>,
) -> laravel::Result<HttpResponse> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::change_signatories, &workflow)
        .await?;

    add(workflow.id, &user, input.level, input.user_id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(
                "Signatory added. Their boxes can be placed by you or the workflow's creator, and then they can sign.",
            ),
        )
        .back())
}
