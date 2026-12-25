use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::{Dates as _, ToSpan};
use laravel::validation::Valid;
use route_macros::post;

use crate::billing;
use crate::http::handlers::platform::plans::invalid;
use crate::messages::Message;
use crate::models::{Plan, Tenant};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct EndTermRequest {
    /// Days from now the term ends: `0` hands it over at once.
    #[validate(min_value(0), max_value(30))]
    pub in_days: i64,
}

/// Moves the end of the organization's term to now, handing it over at once, or to `in_days`
/// from now, asking for a pay-ahead renewal when one is due. Only locally and in tests (`404`
/// elsewhere), to try renewals without waiting a month.
#[post(
    path = "/platform/tenants/{tenant}/term-end",
    group = Platform,
    body = EndTermRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    Valid(request): Valid<EndTermRequest>,
) -> laravel::Result<HttpResponse> {
    if !super::allowed() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    let term = billing::current_term(tenant.id).await?;
    if term.ends_at.is_none() {
        return Err(invalid("in_days", "This term never ends."));
    }
    let before = Plan::find_or_fail(term.plan_id).await?;

    let ends_at = laravel::now().plus(request.in_days.days()).timestamp();
    term.clone().update().ends_at(Some(ends_at)).await?;

    let message = if request.in_days == 0 {
        let next = billing::current_term(tenant.id).await?;
        let plan = Plan::find_or_fail(next.plan_id).await?;
        format!(
            "{}'s term on {} ended; it's on {} now.",
            tenant.name, before.name, plan.name
        )
    } else {
        match billing::renewals::prepare_renewal(tenant.id).await? {
            Some(order) => format!(
                "{}'s term on {} ends in {} days. A renewal of {} was asked for.",
                tenant.name,
                before.name,
                request.in_days,
                order.amount()
            ),
            None => format!(
                "{}'s term on {} ends in {} days.",
                tenant.name, before.name, request.in_days
            ),
        }
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
