use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::handlers::users::access::delete_role_assignment;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{RoleAssignment, User};

/// Deletes a role assignment in any organization.
#[delete(
    path = "/platform/role-assignments/{role_assignment}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut grant): Bound<RoleAssignment>,
) -> laravel::Result<HttpResponse> {
    delete_role_assignment(&mut grant, admin.id).await?;

    Ok(inertia
        .flash("message", Message::info("The role assignment was deleted."))
        .back())
}
