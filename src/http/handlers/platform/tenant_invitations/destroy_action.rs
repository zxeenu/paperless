use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{User, UserCreationRequest};

/// Revokes any organization's invitation that hasn't been accepted, so its link stops working.
#[delete(
    path = "/platform/invitations/{user_creation_request}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(invitation): Bound<UserCreationRequest>,
) -> laravel::Result<HttpResponse> {
    invitation.ensure_open()?;
    invitation.revoke(admin.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The invitation to {} was revoked.", invitation.email)),
        )
        .back())
}
