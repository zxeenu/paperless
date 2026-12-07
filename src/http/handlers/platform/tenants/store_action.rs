use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::ensure_domain_is_a_host;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionName, Role, Tenant, TenantPermission, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTenantRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, alpha_dash, max_length(100), unique(Tenant::slug))]
    pub slug: String,
    /// The host its members sign in on, such as `acme.example.com`.
    #[transform(lowercase)]
    #[validate(required, max_length(255), unique(Tenant::domain))]
    pub domain: String,
    /// The permissions it may use from the start.
    #[serde(default)]
    #[validate(distinct)]
    pub permissions: Vec<PermissionName>,
}

/// Creates an organization with its Admin role and the permissions it may use.
#[post(
    path = "/platform/tenants",
    group = Platform,
    body = StoreTenantRequest,
    responses(302, 422),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<StoreTenantRequest>,
) -> laravel::Result<HttpResponse> {
    let domain = request.domain.trim().to_string();
    ensure_domain_is_a_host(&domain)?;

    let tenant = create!(Tenant {
        name: request.name.trim().to_string(),
        slug: request.slug.trim().to_string(),
        domain: domain,
    })
    .await?;

    TenantPermission::sync(tenant.id, &request.permissions, Some(admin.id)).await?;
    Role::ensure_admin(tenant.id).await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was created.", tenant.name)))
        .back())
}
