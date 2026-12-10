use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use route_macros::put;

use crate::features;
use crate::http::handlers::platform::features::{UpdateFeatureRequest, switchable_flag};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User};

/// Turns a per-organization feature on or off for one organization.
#[put(
    path = "/platform/tenants/{tenant}/features/{feature}",
    group = Platform,
    body = UpdateFeatureRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Params((tenant_id, name)): Params<(uuid::Uuid, String)>,
    request: ValidRequest<UpdateFeatureRequest>,
) -> laravel::Result<HttpResponse> {
    let tenant = Tenant::find(tenant_id)
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let flag = switchable_flag::<Tenant>(&name)?;
    features::switch(flag, Some(&tenant), request.active, Some(admin.id)).await?;

    let label = features::about(&name).label;
    let state = if request.active { "on" } else { "off" };

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{label} is {state} for {}.", tenant.name)),
        )
        .back())
}
