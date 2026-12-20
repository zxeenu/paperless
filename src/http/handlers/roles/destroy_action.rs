use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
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

    if role.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    role.ensure_unprotected()?;

    role.update()
        .deleted_at(Some(laravel::now().timestamp()))
        .deleted_by_user_id(Some(user.id))
        .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theRoleWasDeleted", role = role.name)),
        )
        .back())
}
