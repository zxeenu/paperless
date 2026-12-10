use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::{Bound, Params};
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{ConfigKey, ConfigKeyDefinition, Tenant, TenantConfigRule, User};

/// Takes away the platform's rule for an organization setting in one organization, so the rule
/// for every organization applies there again.
#[delete(
    path = "/platform/tenants/{tenant}/config-rules/{key}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    Params((_, name)): Params<(String, String)>,
) -> laravel::Result<HttpResponse> {
    let key = ConfigKey::from_name(&name).ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    TenantConfigRule::reset(tenant.id, key).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} follows the platform's rule for {} again.",
                tenant.name,
                key.label()
            )),
        )
        .back())
}
