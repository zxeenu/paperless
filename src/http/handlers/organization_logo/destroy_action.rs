use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, TenantPolicy, User};
use crate::tenancy::current_tenant_id;

/// Removes the organization's logo.
#[delete(
    path = "/organization/logo",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN),
    middleware(forbid_impersonation)
)]
pub async fn handler(user: Authenticated<User>, inertia: Inertia) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    Tenant::find_or_fail(tenant_id).await?.remove_logo(&user).await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("organization.theLogoWasRemoved")))
        .back())
}
