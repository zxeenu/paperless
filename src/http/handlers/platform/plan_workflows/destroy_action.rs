use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::PlanWorkflow;

/// Takes a workflow type off a plan, with its packs. Organizations on the plan keep it until
/// their term ends.
#[delete(
    path = "/platform/plan-workflows/{plan_workflow}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, Bound(workflow): Bound<PlanWorkflow>) -> laravel::Result<HttpResponse> {
    let label = workflow.workflow_type.label();
    workflow.delete().await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{label} workflows were taken off the plan.")),
        )
        .back())
}
