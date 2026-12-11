use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::User;
use crate::two_factor;

/// Resets someone's two-factor sign-in, for when they lost their app and their recovery codes:
/// turns it off, signs them out everywhere and emails them. Not for one's own, and not for a
/// platform admin's, which is reset on the server (`laravel user:reset-two-factor`).
#[delete(
    path = "/platform/users/{user}/two-factor",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut user): Bound<User>,
) -> laravel::Result<HttpResponse> {
    if user.id == admin.id {
        laravel::abort!(StatusCode::FORBIDDEN, "You can't reset your own two-factor sign-in.");
    }
    if user.is_platform_admin() {
        laravel::abort!(
            StatusCode::FORBIDDEN,
            "A platform admin's two-factor sign-in is reset on the server, with `laravel user:reset-two-factor`."
        );
    }
    if !user.has_two_factor() {
        laravel::abort!(StatusCode::CONFLICT, "Two-factor sign-in isn't on for them.");
    }

    two_factor::reset(
        &mut user,
        &format!("{}, a platform administrator,", admin.name),
        Some(admin.id),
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
