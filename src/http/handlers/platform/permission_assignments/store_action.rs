use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::super::membership_tenant;
use crate::http::handlers::users::access::grant_permission;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionName, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct PlatformGrantPermissionRequest {
    #[validate(required)]
    pub tenant_id: uuid::Uuid,
    #[validate(required)]
    pub permission: PermissionName,
    #[schemars(with = "Option<String>")]
    pub expires_at: Option<Timestamp>,
}

/// Grants the user a permission in an organization directly, until an optional expiry.
#[post(
    path = "/platform/users/{user}/permission-assignments",
    group = Platform,
    body = PlatformGrantPermissionRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: ValidRequest<PlatformGrantPermissionRequest>,
) -> laravel::Result<HttpResponse> {
    let tenant = membership_tenant(request.tenant_id, user.id).await?;
    grant_permission(tenant.id, user.id, request.permission, request.expires_at, admin.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} can now {} in {}.",
                user.name,
                request.permission.label().to_lowercase(),
                tenant.name
            )),
        )
        .back())
}
