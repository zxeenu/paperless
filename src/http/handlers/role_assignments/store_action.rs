use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::users::access::{assign_role, granted_message};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{TenantUser, User, UserPolicy};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct AssignRoleRequest {
    #[validate(required)]
    pub role_id: uuid::Uuid,
    /// When the assignment lapses; `None` keeps it until it is deactivated.
    #[schemars(with = "Option<String>")]
    pub expires_at: Option<Timestamp>,
}

/// Gives a member a role, until an optional expiry.
#[post(
    path = "/users/{user}/role-assignments",
    group = Web,
    body = AssignRoleRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: ValidRequest<AssignRoleRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage_access, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    let role = assign_role(tenant_id, user.id, request.role_id, request.expires_at, viewer.id).await?;

    let granted = crate::tr!("users.nowHasTheRole", name = user.name, role = role.name);
    let message = granted_message(granted, &user, &role.granted_permissions().await?).await?;

    Ok(inertia.flash("message", message).back())
}
