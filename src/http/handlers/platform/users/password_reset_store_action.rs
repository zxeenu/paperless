use laravel::auth::{Authenticated, Passwords};
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use super::sign_in_domain;
use crate::config::domains::Domains;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::{PASSWORD_RESET_LINK, send_reset_link};
use crate::messages::Message;
use crate::models::User;

/// Emails the user a link to choose a new password. The link opens on one of their organizations'
/// domains, where they sign in, or the platform domain if they belong to none.
#[post(
    path = "/platform/users/{user}/password-reset",
    group = Platform,
    responses(302),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    domains: laravel::config::Section<Domains>,
    passwords: Passwords<User>,
    Bound(user): Bound<User>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    let domain = sign_in_domain(&user, &domains).await?;
    if let Some(link) = send_reset_link(&passwords, &user, &request.url(), &domain).await? {
        inertia.flash(PASSWORD_RESET_LINK, link);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("A password reset link is on its way to {}.", user.email)),
        )
        .back())
}
