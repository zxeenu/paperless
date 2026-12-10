use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::handlers::users::access::delete_permission_assignment;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionAssignment, User};

/// Deletes a permission grant in any organization.
#[delete(
    path = "/platform/permission-assignments/{permission_assignment}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut grant): Bound<PermissionAssignment>,
) -> laravel::Result<HttpResponse> {
    delete_permission_assignment(&mut grant, admin.id).await?;

    Ok(inertia
        .flash("message", Message::info("The permission grant was deleted."))
        .back())
}
