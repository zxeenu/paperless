use laravel::auth::Authenticated;
use laravel::feature::Global;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use route_macros::put;

use super::{UpdateFeatureRequest, switchable_flag};
use crate::features;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::User;

/// Turns an app-wide feature on or off.
#[put(
    path = "/platform/features/{feature}",
    group = Platform,
    body = UpdateFeatureRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Params(name): Params<String>,
    request: ValidRequest<UpdateFeatureRequest>,
) -> laravel::Result<HttpResponse> {
    let flag = switchable_flag::<Global>(&name)?;
    features::switch(flag, None, request.active, Some(admin.id)).await?;

    let label = features::about(&name).label;
    let state = if request.active { "on" } else { "off" };

    Ok(inertia
        .flash("message", Message::info(format!("{label} is {state}.")))
        .back())
}
