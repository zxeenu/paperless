use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::StorePlanWorkflowRequest;
use crate::http::handlers::platform::plans::invalid;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Plan, PlanWorkflow};

/// Makes a workflow type available on a plan, for everyone on it at once. Unlimited plans have
/// every type already (`409`).
#[post(
    path = "/platform/plans/{plan}/workflows",
    group = Platform,
    body = StorePlanWorkflowRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(plan): Bound<Plan>,
    request: ValidRequest<StorePlanWorkflowRequest>,
) -> laravel::Result<HttpResponse> {
    if plan.unlimited {
        laravel::abort!(StatusCode::CONFLICT, "Unlimited plans include every workflow type.");
    }

    let included = plan
        .workflows()
        .filter(PlanWorkflow::workflow_type.eq(request.workflow_type))
        .exists()
        .await?;

    if included {
        return Err(invalid(
            "workflow_type",
            "The plan already includes this workflow type.",
        ));
    }

    create!(PlanWorkflow {
        plan_id: plan.id,
        workflow_type: request.workflow_type,
        max_per_term: request.max_per_term,
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} workflows are now part of {}.",
                request.workflow_type.label(),
                plan.name
            )),
        )
        .back())
}
