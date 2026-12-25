use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::UpdatePlanWorkflowRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::PlanWorkflow;

/// Changes how many workflows of a type a plan allows per term. A raise applies at once, a cut
/// from each organization's next term.
#[patch(
    path = "/platform/plan-workflows/{plan_workflow}",
    group = Platform,
    body = UpdatePlanWorkflowRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(mut workflow): Bound<PlanWorkflow>,
    request: ValidRequest<UpdatePlanWorkflowRequest>,
) -> laravel::Result<HttpResponse> {
    workflow.update().max_per_term(request.max_per_term).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The {} limit was saved.", workflow.workflow_type.label())),
        )
        .back())
}
