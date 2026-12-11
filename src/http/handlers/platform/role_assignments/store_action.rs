use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::super::membership_tenant;
use crate::http::handlers::users::access::assign_role;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct PlatformAssignRoleRequest {
    #[validate(required)]
    pub tenant_id: uuid::Uuid,
    #[validate(required)]
    pub role_id: uuid::Uuid,
    #[schemars(with = "Option<String>")]
    pub expires_at: Option<Timestamp>,
}

/// Gives the user one of an organization's roles, until an optional expiry.
#[post(
    path = "/platform/users/{user}/role-assignments",
    group = Platform,
    body = PlatformAssignRoleRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: ValidRequest<PlatformAssignRoleRequest>,
) -> laravel::Result<HttpResponse> {
    let tenant = membership_tenant(request.tenant_id, user.id).await?;
    let role = assign_role(tenant.id, user.id, request.role_id, request.expires_at, admin.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} now has the {} role in {}.",
                user.name, role.name, tenant.name
            )),
        )
        .back())
}
