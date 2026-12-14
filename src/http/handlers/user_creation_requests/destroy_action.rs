use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{User, UserCreationRequest, UserPolicy};

/// Revokes an invitation that hasn't been accepted, so its link stops working. For those who may
/// add people.
#[delete(
    path = "/user-creation-requests/{user_creation_request}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<UserCreationRequest>::new())
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(invitation): Bound<UserCreationRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    if !invitation.is_open() {
        laravel::abort!(
            StatusCode::CONFLICT,
            "This invitation was already used, revoked or has expired."
        );
    }

    invitation.revoke(viewer.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The invitation to {} was revoked.", invitation.email)),
        )
        .back())
}
