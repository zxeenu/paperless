use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, RolePolicy, User};

/// Protects a role, so the organization can't change, deactivate or delete it, and someone in
/// the organization always holds it.
#[post(
    path = "/roles/{role}/protection",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Role>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut role): Bound<Role>,
) -> laravel::Result<HttpResponse> {
    user.authorize(RolePolicy::protect, ()).await?;
    role.set_protected(true).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The {} role is now protected.", role.name)),
        )
        .back())
}
