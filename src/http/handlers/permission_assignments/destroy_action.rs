use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::handlers::users::access::delete_permission_assignment;
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionAssignment, User, UserPolicy};

/// Deletes a direct permission grant. Only platform admins may; others deactivate it.
#[delete(
    path = "/permission-assignments/{permission_assignment}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<PermissionAssignment>::new())
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(mut assignment): Bound<PermissionAssignment>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::delete_access, ()).await?;

    delete_permission_assignment(&mut assignment, viewer.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.thePermissionGrantWasDeleted")),
        )
        .back())
}
