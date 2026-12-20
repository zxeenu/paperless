use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::users::access::{grant_permission, granted_message};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{PermissionName, TenantUser, User, UserPolicy};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct GrantPermissionRequest {
    #[validate(required)]
    pub permission: PermissionName,
    /// When the grant lapses; `None` keeps it until it is deactivated.
    #[schemars(with = "Option<String>")]
    pub expires_at: Option<Timestamp>,
}

/// Grants a member a permission directly, outside any role, until an optional expiry.
#[post(
    path = "/users/{user}/permission-assignments",
    group = Web,
    body = GrantPermissionRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: ValidRequest<GrantPermissionRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage_access, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    grant_permission(tenant_id, user.id, request.permission, request.expires_at, viewer.id).await?;

    let granted = crate::tr!(
        "users.canNow",
        name = user.name,
        permission = request.permission.label().to_lowercase()
    );
    let message = granted_message(granted, &user, &[request.permission]).await?;

    Ok(inertia.flash("message", message).back())
}
