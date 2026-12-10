use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, User};

/// Lifts a role's protection, so its organization's role managers can change it again.
#[delete(
    path = "/platform/roles/{role}/protection",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut role): Bound<Role>,
) -> laravel::Result<HttpResponse> {
    role.set_protected(false).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The {} role is no longer protected.", role.name)),
        )
        .back())
}
