use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::organization_logo::StoreLogoRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User};

/// Uploads an organization's logo, replacing the one it had.
#[post(
    path = "/platform/tenants/{tenant}/logo",
    group = Platform,
    responses(302, 404, 422),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    request: ValidRequest<StoreLogoRequest>,
) -> laravel::Result<HttpResponse> {
    tenant.replace_logo(&request.logo, &admin).await?;

    Ok(inertia
        .flash("message", Message::info(format!("{}'s logo was updated.", tenant.name)))
        .back())
}
