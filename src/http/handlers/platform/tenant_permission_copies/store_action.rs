use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, TenantPermission, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct CopyTenantPermissionsRequest {
    /// The organization whose allowed permissions are copied.
    pub from_tenant_id: uuid::Uuid,
}

/// Gives an organization exactly the permissions another one is allowed.
#[post(
    path = "/platform/tenants/{tenant}/permission-copies",
    group = Platform,
    body = CopyTenantPermissionsRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    request: ValidRequest<CopyTenantPermissionsRequest>,
) -> laravel::Result<HttpResponse> {
    let source = Tenant::find(request.from_tenant_id).await?;
    let Some(source) = source.filter(|source| source.id != tenant.id) else {
        let mut errors = InvalidInput::new();
        errors.add("from_tenant_id", "Choose another organization.");
        return Err(errors.into());
    };

    let permissions = TenantPermission::allowed(source.id).await?;
    TenantPermission::sync(tenant.id, &permissions, Some(admin.id)).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} now has {}'s permissions.", tenant.name, source.name)),
        )
        .back())
}
