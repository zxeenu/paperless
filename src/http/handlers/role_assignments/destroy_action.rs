use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::handlers::users::access::delete_role_assignment;
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{RoleAssignment, User, UserPolicy};

/// Deletes a role assignment. Only platform admins may; others deactivate it.
#[delete(
    path = "/role-assignments/{role_assignment}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<RoleAssignment>::new())
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(mut assignment): Bound<RoleAssignment>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::delete_access, ()).await?;

    delete_role_assignment(&mut assignment, viewer.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theRoleAssignmentWasDeleted")),
        )
        .back())
}
