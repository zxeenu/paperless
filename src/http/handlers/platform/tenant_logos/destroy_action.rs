use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User};

/// Removes an organization's logo.
#[delete(
    path = "/platform/tenants/{tenant}/logo",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
) -> laravel::Result<HttpResponse> {
    tenant.remove_logo(&admin).await?;

    Ok(inertia
        .flash("message", Message::info(format!("{}'s logo was removed.", tenant.name)))
        .back())
}
