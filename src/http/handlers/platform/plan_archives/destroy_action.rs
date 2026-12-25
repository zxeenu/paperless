use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::Timestamp;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Plan;

/// Brings an archived plan back, so it can be chosen again.
#[delete(
    path = "/platform/plans/{plan}/archive",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, Bound(mut plan): Bound<Plan>) -> laravel::Result<HttpResponse> {
    plan.update().archived_at(None::<Timestamp>).await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} is offered again.", plan.name)))
        .back())
}
