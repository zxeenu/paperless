use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use super::{config_key, ensure_organization_may_change};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKeyDefinition, DynamicTenantConfig, TenantPolicy, User};
use crate::tenancy::current_tenant_id;

/// Puts one of the organization's settings back to its default.
#[delete(
    path = "/organization/configs/{key}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let key = config_key(&name)?;
    ensure_organization_may_change(tenant_id, key).await?;

    DynamicTenantConfig::reset(tenant_id, key).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("organization.isBackToIts", key = key.label())),
        )
        .back())
}
