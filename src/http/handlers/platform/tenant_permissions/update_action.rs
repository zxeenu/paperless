use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionName, Tenant, TenantPermission, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateTenantPermissionsRequest {
    #[serde(default)]
    #[validate(distinct)]
    pub permissions: Vec<PermissionName>,
}

/// Sets the permissions an organization may use. Roles and grants keep permissions taken away,
/// but they stop working there until they are allowed again.
#[patch(
    path = "/platform/tenants/{tenant}/permissions",
    group = Platform,
    body = UpdateTenantPermissionsRequest,
    responses(302, 404, 422),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    request: ValidRequest<UpdateTenantPermissionsRequest>,
) -> laravel::Result<HttpResponse> {
    TenantPermission::sync(tenant.id, &request.permissions, Some(admin.id)).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{}'s permissions were saved.", tenant.name)),
        )
        .back())
}
