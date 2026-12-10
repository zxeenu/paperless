use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use super::config_key;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKeyDefinition, DynamicPlatformConfig, User};

/// Puts one of the platform's settings back to its default.
#[delete(
    path = "/platform/configs/{key}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
) -> laravel::Result<HttpResponse> {
    let key = config_key(&name)?;

    DynamicPlatformConfig::reset(key).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} is back to its default.", key.label())),
        )
        .back())
}
