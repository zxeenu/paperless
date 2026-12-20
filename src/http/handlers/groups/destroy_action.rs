use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Group, GroupPolicy, User};

/// Deletes a group. Folders shared with it stop being shown to its members.
#[delete(
    path = "/groups/{group}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Group>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut group): Bound<Group>,
) -> laravel::Result<HttpResponse> {
    user.authorize(GroupPolicy::manage, ()).await?;

    if group.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    group.soft_delete(user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theGroupWasDeleted", group = group.name)),
        )
        .back())
}
