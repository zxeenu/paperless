use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TenantPolicy, User};
use crate::tenancy::CurrentTenant;

/// Removes the organization's logo.
#[delete(
    path = "/organization/logo",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    tenant.remove_logo(&user).await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("organization.theLogoWasRemoved")))
        .back())
}
