use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::put;

use crate::billing;
use crate::http::handlers::platform::plans::{invalid, parse_price};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{OrderKind, OrderStatus, Plan, Tenant, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateTenantPlanRequest {
    #[validate(required)]
    pub plan_id: uuid::Uuid,
    /// How it's paid for: `waived`, `paid` (collected off the platform), `active_unpaid` (bill
    /// monthly) or `awaiting_payment` (ask for payment now).
    #[validate(required)]
    pub status: OrderStatus,
    /// A different amount than the plan's price, as typed, such as `1250.50`.
    #[validate(max_length(30))]
    pub amount: Option<String>,
    /// Why it's given, kept with the record.
    #[validate(max_length(1000))]
    pub reason: Option<String>,
    /// `now` when empty.
    pub starts: Option<GivenStart>,
}

/// When a given plan starts: `now`, ending the current term, or `term_end`, as the next term.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, laravel::Enum, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum GivenStart {
    Now,
    TermEnd,
}

/// Moves an organization to a plan as a new term from now, recorded as a request decided at once:
/// waived, marked paid or billed monthly puts it into effect now; asking for payment holds it
/// until it's paid. It doesn't renew; when it ends the organization falls back to free. Any plan
/// on offer may be given, private ones and Unlimited included; archived ones can't (`422`), nor
/// while the organization has a plan request open (`422`).
#[put(
    path = "/platform/tenants/{tenant}/plan",
    group = Platform,
    body = UpdateTenantPlanRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    Valid(request): Valid<UpdateTenantPlanRequest>,
) -> laravel::Result<HttpResponse> {
    let Some(plan) = Plan::find(request.plan_id)
        .await?
        .filter(|plan| plan.archived_at.is_none())
    else {
        return Err(invalid("plan_id", "Choose a plan that's on offer."));
    };
    let charged = matches!(
        request.status,
        OrderStatus::Paid | OrderStatus::ActiveUnpaid | OrderStatus::AwaitingPayment
    );
    if !charged && request.status != OrderStatus::Waived {
        return Err(invalid("status", "Choose how it's paid for."));
    }
    if charged && plan.unlimited {
        return Err(invalid(
            "status",
            "Unlimited is only ever given with the payment waived.",
        ));
    }
    let starts = request.starts.unwrap_or(GivenStart::Now);
    let term = billing::current_term(tenant.id).await?;
    if starts == GivenStart::TermEnd && term.ends_at.is_none() {
        return Err(invalid("starts", "This term never ends. Start the plan now instead."));
    }
    // What's given replaces an automatic renewal still waiting to be paid.
    billing::renewals::cancel_unpaid_renewals(&term, "A platform admin gave another plan.").await?;
    if billing::request_open(tenant.id, OrderKind::Plan).await? {
        return Err(invalid(
            "plan_id",
            &format!(
                "{} has a plan request open. Decide on it on the Billing page first.",
                tenant.name
            ),
        ));
    }
    let adjusted = match request
        .amount
        .as_deref()
        .map(str::trim)
        .filter(|amount| charged && !amount.is_empty())
    {
        Some(amount) => Some(parse_price("amount", amount, plan.currency)?),
        None => None,
    };
    let reason = request
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|reason| !reason.is_empty());

    let from = match starts {
        GivenStart::Now => billing::GivenFrom::Now,
        GivenStart::TermEnd => billing::GivenFrom::TermEnd,
    };
    let order = billing::give_plan(
        tenant.id,
        &plan,
        from,
        request.status,
        &user,
        reason.map(str::to_string),
        adjusted,
    )
    .await?;
    billing::notices::request_decided(&order).await;

    let how = match request.status {
        OrderStatus::Waived => "with the payment waived",
        OrderStatus::Paid => "marked paid",
        OrderStatus::ActiveUnpaid => "to be billed monthly",
        _ => "",
    };
    let message = match (request.status, starts) {
        (OrderStatus::AwaitingPayment, _) => format!(
            "Payment for {} was asked of {}. It goes into effect once it's paid.",
            plan.name, tenant.name
        ),
        (_, GivenStart::TermEnd) => format!("{} moves to {} when this term ends, {how}.", tenant.name, plan.name),
        _ => format!("{} is now on {}, {how}.", tenant.name, plan.name),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
