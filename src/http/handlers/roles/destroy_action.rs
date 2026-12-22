use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, RolePolicy, User};

/// Deletes a role, which takes it from everyone holding it. Only platform admins may.
#[delete(
    path = "/roles/{role}",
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
    user.authorize(RolePolicy::delete, ()).await?;

    role.ensure_exists()?;
    role.ensure_unprotected()?;

    role.soft_delete(user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theRoleWasDeleted", role = role.name)),
        )
        .back())
}
