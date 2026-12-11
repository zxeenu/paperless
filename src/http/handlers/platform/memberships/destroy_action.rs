use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::events::workflows::WorkflowChanged;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TenantUser, User};

/// Removes the user from an organization, deactivating their roles and direct grants there, as the
/// organization's own Remove does.
#[delete(
    path = "/platform/memberships/{tenant_user}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(membership): Bound<TenantUser>,
) -> laravel::Result<HttpResponse> {
    TenantUser::remove(membership.tenant_id, membership.user_id, admin.id).await?;
    WorkflowChanged::announce_for_signatory(membership.tenant_id, membership.user_id).await;

    Ok(inertia
        .flash("message", Message::info("They were removed from the organization."))
        .back())
}
