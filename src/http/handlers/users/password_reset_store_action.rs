use laravel::auth::{Authenticated, Authorizable, Passwords};
use laravel::http::Request;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use super::{managed_member, reset_link_problem};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::{PASSWORD_RESET_LINK, send_reset_link};
use crate::messages::Message;
use crate::models::{Tenant, User, UserLog, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Emails a member a link to choose a new password, on this organization's domain.
#[post(
    path = "/users/{user}/password-reset",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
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

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    managed_member(&viewer, tenant_id, &user).await?;
    if let Some(problem) = reset_link_problem(&user) {
        return Ok(inertia.flash("message", Message::warning(problem)).back());
    }
    let tenant = Tenant::find_or_fail(tenant_id).await?;

    if let Some(link) = send_reset_link(&passwords, &user, &request.url(), &tenant.domain).await? {
        inertia.flash(PASSWORD_RESET_LINK, link);
    }
    UserLog::record(user.id, Some(tenant_id), Some(viewer.id), "password.reset_sent", None).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("A password reset link is on its way to {}.", user.email)),
        )
        .back())
}
