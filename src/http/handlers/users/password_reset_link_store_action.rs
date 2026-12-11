use laravel::auth::{Authenticated, Authorizable, Passwords};
use laravel::http::Request;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use super::{managed_member, reset_link_problem};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::{PASSWORD_RESET_LINK, create_reset_link};
use crate::messages::Message;
use crate::models::{Tenant, User, UserLog, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Makes a member a link to choose a new password, on this organization's domain, without
/// emailing it, for the manager to send however suits them.
#[post(
    path = "/users/{user}/password-reset-link",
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

    match create_reset_link(&passwords, &user, &request.url(), &tenant.domain).await? {
        Some(link) => {
            UserLog::record(
                user.id,
                Some(tenant_id),
                Some(viewer.id),
                "password.reset_link_created",
                None,
            )
            .await?;
            Ok(inertia.flash(PASSWORD_RESET_LINK, link).back())
        }
        None => Ok(inertia.flash("message", Message::warning(too_soon(&user))).back()),
    }
}

pub(crate) fn too_soon(user: &User) -> String {
    format!(
        "A link for {} was made less than a minute ago. Wait a moment, then try again.",
        user.name
    )
}
