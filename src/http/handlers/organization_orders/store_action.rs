use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, Valid};
use route_macros::post;

use crate::billing::{self, CurrentPlan};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{OrderKind, Plan, PlanWorkflow, PlanWorkflowTopUp, TenantPolicy, User};
use crate::tenancy::CurrentTenant;

/// A plan to move to, or packs of extra workflows for this term.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreOrderRequest {
    #[validate(required)]
    pub kind: OrderKind,
    /// On a plan request.
    pub plan_id: Option<uuid::Uuid>,
    /// On a top-up request.
    #[validate(max_items(20))]
    pub packs: Option<Vec<PackRequest>>,
    /// For the platform admin who decides.
    #[validate(max_length(1000))]
    pub note: Option<String>,
}

#[laravel::input]
#[derive(schemars::JsonSchema)]
pub struct PackRequest {
    #[validate(required)]
    pub top_up_id: uuid::Uuid,
    #[validate(required, min_value(1), max_value(100))]
    pub quantity: i64,
}

/// Asks a platform admin for a plan or for packs of workflows, priced now: a new term, an
/// upgrade for the prorated difference, or a downgrade from the next term. Needs
/// `organization.manage`, and billing on.
#[post(
    path = "/organization/orders",
    group = Web,
    body = StoreOrderRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    current: CurrentPlan,
    inertia: Inertia,
    Valid(request): Valid<StoreOrderRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;
    current.ensure_billing()?;

    let CurrentPlan {
        term,
        plan: current,
        limits,
        ..
    } = current;
    if limits.unlimited {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.nothingToAsk"));
    }

    match request.kind {
        OrderKind::Plan => {
            let plan = match request.plan_id {
                Some(id) => Plan::find(id).await?,
                None => return Err(invalid("plan_id", crate::tr!("billing.choosePlan"))),
            };
            let plan = match plan {
                Some(plan) if plan.is_offered_to(tenant.id).await? => plan,
                _ => return Err(invalid("plan_id", crate::tr!("billing.planNotOffered"))),
            };
            if plan.id == current.id && term.ends_at.is_none_or(|_| current.price_minor == 0) {
                return Err(invalid("plan_id", crate::tr!("billing.alreadyOnPlan")));
            }

            let order = billing::request_plan(tenant.id, &plan, &user, request.note).await?;
            if plan.is_default {
                return Ok(inertia
                    .flash(
                        "message",
                        Message::info(crate::tr!("billing.freeScheduled", plan = plan.name)),
                    )
                    .back());
            }
            billing::notices::request_waiting(&order).await;
        }
        OrderKind::TopUp => {
            let wanted = request.packs.unwrap_or_default();
            if wanted.is_empty() {
                return Err(invalid("packs", crate::tr!("billing.choosePacks")));
            }

            let mut packs: Vec<(PlanWorkflowTopUp, i64)> = Vec::new();
            for (index, wanted) in wanted.iter().enumerate() {
                let field = format!("packs.{index}.top_up_id");
                if packs.iter().any(|(pack, _)| pack.id == wanted.top_up_id) {
                    return Err(invalid(&field, crate::tr!("billing.packTwice")));
                }
                let offered = match PlanWorkflowTopUp::find(wanted.top_up_id).await? {
                    Some(pack) if pack.archived_at.is_none() && pack.currency == term.currency => {
                        let workflow = PlanWorkflow::find_or_fail(pack.plan_workflow_id).await?;
                        let limited = matches!(limits.workflow(workflow.workflow_type), Some(Some(_)));
                        (workflow.plan_id == current.id && limited).then_some(pack)
                    }
                    _ => None,
                };
                let Some(pack) = offered else {
                    return Err(invalid(&field, crate::tr!("billing.packNotOffered")));
                };
                packs.push((pack, wanted.quantity));
            }

            let order = billing::request_top_up(tenant.id, &packs, &user, request.note).await?;
            billing::notices::request_waiting(&order).await;
        }
    }

    Ok(inertia
        .flash("message", Message::info(crate::tr!("billing.requestSent")))
        .back())
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}
