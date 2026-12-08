use laravel::auth::{Authenticated, Authorizable, Passwords};
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use super::managed_member;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::send_reset_link;
use crate::messages::Message;
use crate::models::{Tenant, User, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Emails a member a link to choose a new password, on this organization's domain.
#[post(
    path = "/users/{user}/password-reset",
    group = Web,
    responses(302, 403, 404),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    passwords: Passwords<User>,
    Bound(user): Bound<User>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(500))?;
    managed_member(&viewer, tenant_id, &user).await?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;

    send_reset_link(&passwords, &user, &request.url(), &tenant.domain).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("A password reset link is on its way to {}.", user.email)),
        )
        .back())
}
