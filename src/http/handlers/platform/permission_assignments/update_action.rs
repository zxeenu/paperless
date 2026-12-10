use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use crate::http::handlers::users::access::{UpdateGrantRequest, update_permission_assignment};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionAssignment, User};

/// Changes when a permission grant in any organization expires, or deactivates or reactivates it.
#[patch(
    path = "/platform/permission-assignments/{permission_assignment}",
    group = Platform,
    body = UpdateGrantRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut grant): Bound<PermissionAssignment>,
    request: ValidRequest<UpdateGrantRequest>,
) -> laravel::Result<HttpResponse> {
    update_permission_assignment(&mut grant, &request, admin.id).await?;

    Ok(inertia
        .flash("message", Message::info("The permission grant was saved."))
        .back())
}
