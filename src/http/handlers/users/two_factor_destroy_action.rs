use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use super::managed_member;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User, UserPolicy};
use crate::tenancy::current_tenant_id;
use crate::two_factor;

/// Resets a member's two-factor sign-in, for when they lost their app and their recovery codes:
/// turns it off, signs them out everywhere and emails them. Check who they are outside Paperless
/// first. Nobody resets their own, and a platform admin's is reset on the server.
#[delete(
    path = "/users/{user}/two-factor",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(mut user): Bound<User>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    managed_member(&viewer, tenant_id, &user).await?;

    if user.id == viewer.id {
        laravel::abort!(StatusCode::FORBIDDEN, "You can't reset your own two-factor sign-in.");
    }
    if user.is_platform_admin() {
        laravel::abort!(StatusCode::FORBIDDEN);
    }
    if !user.has_two_factor() {
        laravel::abort!(StatusCode::CONFLICT, "Two-factor sign-in isn't on for them.");
    }

    let tenant = Tenant::find_or_fail(tenant_id).await?;
    two_factor::reset(
        &mut user,
        &format!("{}, an administrator of {},", viewer.name, tenant.name),
        Some(viewer.id),
    )
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{}'s two-factor sign-in was reset, and they were signed out.",
                user.name
            )),
        )
        .back())
}
