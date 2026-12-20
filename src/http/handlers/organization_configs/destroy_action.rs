use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use super::{config_key, ensure_organization_may_change};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKeyDefinition, DynamicTenantConfig, TenantPolicy, User};
use crate::tenancy::CurrentTenant;

/// Puts one of the organization's settings back to its default.
#[delete(
    path = "/organization/configs/{key}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    Params(name): Params<String>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let key = config_key(&name)?;
    ensure_organization_may_change(tenant.id, key).await?;

    DynamicTenantConfig::reset(tenant.id, key).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("organization.isBackToIts", key = key.label())),
        )
        .back())
}
