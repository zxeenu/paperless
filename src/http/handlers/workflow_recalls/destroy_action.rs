use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use super::withdraw;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflowRecall, User};

/// Withdraws the user's own recall request while it waits, so the workflow carries on.
#[delete(
    path = "/workflow-recalls/{document_workflow_recall}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflowRecall>::new()),
    middleware(LockModel::<DocumentWorkflowRecall>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(recall): Bound<DocumentWorkflowRecall>,
) -> laravel::Result<HttpResponse> {
    withdraw(recall.id, &user).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info("You withdrew the recall request. The workflow carries on."),
        )
        .back())
}
