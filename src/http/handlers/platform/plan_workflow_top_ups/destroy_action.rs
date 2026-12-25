use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::PlanWorkflowTopUp;

/// Takes a pack off sale. It's archived, not deleted, so requests that bought it keep it.
#[delete(
    path = "/platform/plan-workflow-top-ups/{plan_workflow_top_up}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, Bound(mut pack): Bound<PlanWorkflowTopUp>) -> laravel::Result<HttpResponse> {
    if pack.archived_at.is_none() {
        pack.update().archived_at(Some(laravel::now().timestamp())).await?;
    }

    Ok(inertia
        .flash("message", Message::info("The pack was taken off sale."))
        .back())
}
