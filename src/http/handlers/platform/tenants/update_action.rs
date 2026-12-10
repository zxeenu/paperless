use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::ensure_domain_is_a_host;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateTenantRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, alpha_dash, max_length(100), unique(Tenant::slug, ignore = route("tenant")))]
    pub slug: String,
    /// Changing it moves the organization: members must sign in again on the new host.
    #[transform(lowercase)]
    #[validate(required, max_length(255), unique(Tenant::domain, ignore = route("tenant")))]
    pub domain: String,
}

/// Renames an organization or moves it to another domain.
#[patch(
    path = "/platform/tenants/{tenant}",
    group = Platform,
    body = UpdateTenantRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut tenant): Bound<Tenant>,
    request: ValidRequest<UpdateTenantRequest>,
) -> laravel::Result<HttpResponse> {
    let domain = request.domain.trim().to_string();
    ensure_domain_is_a_host(&domain)?;

    tenant
        .update()
        .name(request.name.trim().to_string())
        .slug(request.slug.trim().to_string())
        .domain(domain)
        .await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", tenant.name)))
        .back())
}
