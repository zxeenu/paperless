use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TenantUser, User, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Removes someone from the organization. Their roles and direct grants here are deactivated, not
/// deleted, so they come back switched off if the person is added again. Their account, and any
/// other organizations they belong to, are left alone.
#[delete(
    path = "/users/{user}/membership",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    if user.id == viewer.id {
        laravel::abort!(StatusCode::CONFLICT, "You can't remove yourself from the organization.");
    }
    if user.is_platform_admin() {
        laravel::abort!(
            StatusCode::CONFLICT,
            "Platform admins can only be removed on the platform."
        );
    }
    TenantUser::remove(tenant_id, user.id, viewer.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} was removed from the organization.", user.name)),
        )
        .back())
}
