use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKey, ConfigKeyDefinition, PlatformConfigRule, User};

/// Takes away the platform's rule for an organization setting, so each organization chooses again.
#[delete(
    path = "/platform/config-rules/{key}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
) -> laravel::Result<HttpResponse> {
    let key = ConfigKey::from_name(&name).ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    PlatformConfigRule::reset(key).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("Organizations choose {} again.", key.label())),
        )
        .back())
}
