use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::put;

use super::{config_key, ensure_organization_may_change};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKeyDefinition, DynamicTenantConfig, TenantPolicy, User};
use crate::tenancy::current_tenant_id;

/// A setting's new value: text, `true`/`false`, a number or an object, as the setting's type says.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateConfigRequest {
    pub value: serde_json::Value,
}

/// Sets one of the organization's settings.
#[put(
    path = "/organization/configs/{key}",
    group = Web,
    body = UpdateConfigRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
    request: ValidRequest<UpdateConfigRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let key = config_key(&name)?;
    ensure_organization_may_change(tenant_id, key).await?;

    if let Err(message) = key.check(&request.value) {
        let mut errors = InvalidInput::new();
        errors.add("value", message);
        return Err(errors.into());
    }

    DynamicTenantConfig::set(tenant_id, key, request.value.clone(), user.id).await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", key.label())))
        .back())
}
