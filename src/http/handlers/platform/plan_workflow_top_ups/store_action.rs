use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::StoreTopUpRequest;
use crate::http::handlers::platform::plans::{invalid, parse_price};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Plan, PlanWorkflow, PlanWorkflowTopUp};

/// Puts a pack of extra workflows on sale to organizations on the plan, priced in its currency.
#[post(
    path = "/platform/plan-workflows/{plan_workflow}/top-ups",
    group = Platform,
    body = StoreTopUpRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(workflow): Bound<PlanWorkflow>,
    request: ValidRequest<StoreTopUpRequest>,
) -> laravel::Result<HttpResponse> {
    let plan = Plan::find_or_fail(workflow.plan_id).await?;
    let price = parse_price("price", &request.price, plan.currency)?;

    if price.minor == 0 {
        return Err(invalid("price", "A pack needs a price."));
    }

    create!(PlanWorkflowTopUp {
        plan_workflow_id: workflow.id,
        workflows: request.workflows,
        price_minor: price.minor,
        currency: price.currency,
        archived_at: None,
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} extra workflows now sell for {price}.", request.workflows)),
        )
        .back())
}
