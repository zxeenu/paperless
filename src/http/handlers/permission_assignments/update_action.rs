use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use crate::http::handlers::users::access::{UpdateGrantRequest, update_permission_assignment};
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionAssignment, User, UserPolicy};

/// Changes when a direct permission grant expires, or deactivates or reactivates it.
#[patch(
    path = "/permission-assignments/{permission_assignment}",
    group = Web,
    body = UpdateGrantRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<PermissionAssignment>::new())
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(mut assignment): Bound<PermissionAssignment>,
    request: ValidRequest<UpdateGrantRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage_access, ()).await?;

    update_permission_assignment(&mut assignment, &request, viewer.id).await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("users.thePermissionGrantWas")))
        .back())
}
