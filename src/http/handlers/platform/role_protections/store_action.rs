use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, User};

/// Protects a role, so its organization can't change, deactivate or delete it, and someone in
/// the organization always holds it.
#[post(
    path = "/platform/roles/{role}/protection",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut role): Bound<Role>,
) -> laravel::Result<HttpResponse> {
    role.set_protected(true).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The {} role is now protected.", role.name)),
        )
        .back())
}
