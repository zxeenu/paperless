use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use route_macros::put;

use super::UpdateConfigRuleRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::dynamic_tenant_config::ensure_fits;
use crate::models::{ConfigKey, ConfigKeyDefinition, PlatformConfigRule, User};

/// Sets an organization setting for every organization, and whether they may change it.
#[put(
    path = "/platform/config-rules/{key}",
    group = Platform,
    body = UpdateConfigRuleRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
    request: ValidRequest<UpdateConfigRuleRequest>,
) -> laravel::Result<HttpResponse> {
    let key = ConfigKey::from_name(&name).ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    ensure_fits(key, &request.value).await?;

    PlatformConfigRule::set(key, request.setting(), admin.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} is set for every organization.", key.label())),
        )
        .back())
}
