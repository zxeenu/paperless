use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Plan;

/// Archives a plan: organizations already on it keep it, but it can't be chosen for new terms.
/// The default plan can't be archived (`409`).
#[post(
    path = "/platform/plans/{plan}/archive",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, Bound(mut plan): Bound<Plan>) -> laravel::Result<HttpResponse> {
    if plan.is_default {
        laravel::abort!(
            StatusCode::CONFLICT,
            "The default plan is the one organizations fall back to, so it can't be archived."
        );
    }

    if plan.archived_at.is_none() {
        plan.update().archived_at(Some(laravel::now().timestamp())).await?;
    }

    Ok(inertia
        .flash("message", Message::info(format!("{} was archived.", plan.name)))
        .back())
}
