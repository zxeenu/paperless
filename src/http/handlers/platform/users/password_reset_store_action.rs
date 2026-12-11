use laravel::auth::{Authenticated, Passwords};
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use super::reset_link_domain;
use crate::config::domains::Domains;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::{PASSWORD_RESET_LINK, send_reset_link};
use crate::messages::Message;
use crate::models::{User, UserLog};

/// Emails the user a link to choose a new password, which opens where they sign in.
#[post(
    path = "/platform/users/{user}/password-reset",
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

    if let Some(link) = send_reset_link(&passwords, &user, &request.url(), &domain).await? {
        inertia.flash(PASSWORD_RESET_LINK, link);
    }
    UserLog::record(user.id, None, Some(admin.id), "password.reset_sent", None).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("A password reset link is on its way to {}.", user.email)),
        )
        .back())
}
