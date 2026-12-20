use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::put;

use super::config_key;
use crate::http::handlers::organization_configs::update_action::UpdateConfigRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKeyDefinition, DynamicPlatformConfig, User};

/// Sets one of the platform's settings.
#[put(
    path = "/platform/configs/{key}",
    group = Platform,
    body = UpdateConfigRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
    request: ValidRequest<UpdateConfigRequest>,
) -> laravel::Result<HttpResponse> {
    let key = config_key(&name)?;

    if let Err(message) = key.check(&request.value) {
        let mut errors = InvalidInput::new();
        errors.add("value", crate::i18n::translate(crate::i18n::ENGLISH, message, &[]));
        return Err(errors.into());
    }

    DynamicPlatformConfig::set(key, request.value.clone(), admin.id).await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", key.label())))
        .back())
}
