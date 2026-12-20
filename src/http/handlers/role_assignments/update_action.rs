use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use crate::http::handlers::users::access::{UpdateGrantRequest, update_role_assignment};
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{RoleAssignment, User, UserPolicy};

/// Changes when a role assignment expires, or deactivates or reactivates it.
#[patch(
    path = "/role-assignments/{role_assignment}",
    group = Web,
    body = UpdateGrantRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<RoleAssignment>::new())
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(mut assignment): Bound<RoleAssignment>,
    request: ValidRequest<UpdateGrantRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage_access, ()).await?;

    update_role_assignment(&mut assignment, &request, viewer.id).await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("users.theRoleAssignmentWas")))
        .back())
}
