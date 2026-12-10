use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, RolePolicy, User};

/// Lifts a role's protection, so the organization's role managers can change it again.
#[delete(
    path = "/roles/{role}/protection",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Role>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut role): Bound<Role>,
) -> laravel::Result<HttpResponse> {
    user.authorize(RolePolicy::protect, ()).await?;
    role.set_protected(false).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The {} role is no longer protected.", role.name)),
        )
        .back())
}
