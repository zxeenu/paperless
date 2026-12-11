use laravel::auth::{Authenticated, Passwords};
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use super::reset_link_domain;
use crate::config::domains::Domains;
use crate::http::handlers::users::password_reset_link_store_action::too_soon;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::{PASSWORD_RESET_LINK, create_reset_link};
use crate::messages::Message;
use crate::models::{User, UserLog};

/// Makes the user a link to choose a new password without emailing it, for the admin to send
/// however suits them. It opens where the user signs in, as an emailed link does.
#[post(
    path = "/platform/users/{user}/password-reset-link",
    group = Platform,
    responses(StatusCode::FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    domains: laravel::config::Section<Domains>,
    passwords: Passwords<User>,
    Bound(user): Bound<User>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    let domain = match reset_link_domain(&user, &domains).await? {
        Ok(domain) => domain,
        Err(problem) => return Ok(inertia.flash("message", Message::warning(problem)).back()),
    };

    match create_reset_link(&passwords, &user, &request.url(), &domain).await? {
        Some(link) => {
            UserLog::record(user.id, None, Some(admin.id), "password.reset_link_created", None).await?;
            Ok(inertia.flash(PASSWORD_RESET_LINK, link).back())
        }
        None => Ok(inertia.flash("message", Message::warning(too_soon(&user))).back()),
    }
}
