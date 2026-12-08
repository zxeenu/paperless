use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, TenantUser, User};

/// Removes the user from an organization. Their roles and grants there stay on record but stop
/// mattering, since they can no longer open the organization's pages.
#[delete(
    path = "/platform/memberships/{tenant_user}",
    group = Platform,
    responses(302, 409),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(membership): Bound<TenantUser>,
) -> laravel::Result<HttpResponse> {
    Role::ensure_not_last_protected_holder(membership.tenant_id, membership.user_id).await?;

    TenantUser::query()
        .filter(TenantUser::id.eq(membership.id))
        .delete()
        .await?;

    Ok(inertia
        .flash("message", Message::info("They were removed from the organization."))
        .back())
}
