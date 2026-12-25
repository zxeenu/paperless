//! What follows a term when it ends: a scheduled plan, an automatic renewal, or free. See
//! `docs/billing-design.md` §10.

use laravel::db;
use laravel::db::sqlx::types::uuid::Uuid;
use laravel::model::create;
use laravel::time::{Dates as _, Timestamp, ToSpan};

use super::{current_term, request_open, start_term};
use crate::models::{
    Order, OrderItem, OrderKind, OrderStatus, Plan, PlanChange, RenewalPayment, Subscription, WorkflowType,
};
use crate::money::Money;

/// How long before a term ends a pay-ahead renewal is asked for.
pub const PAY_AHEAD_DAYS: i64 = 7;

/// Why a pay-ahead renewal still unpaid at the term's end is cancelled. The organization sees it.
const ENDED_UNPAID: &str = "The term ended before the renewal was paid.";

/// The plan `term` renews on by itself, if it does: auto-renew is on, nothing else is scheduled,
/// and its plan isn't archived, free or Unlimited. Private plans renew whoever they're offered to.
pub async fn renewing_plan(term: &Subscription) -> laravel::Result<Option<Plan>> {
    if !term.renews_automatically || term.next_plan_id.is_some() || term.ends_at.is_none() {
        return Ok(None);
    }
    let plan = Plan::find_or_fail(term.plan_id).await?;

    Ok((plan.archived_at.is_none() && !plan.unlimited && !plan.is_default).then_some(plan))
}

/// What renewing `term` on `plan` costs: the price agreed for it, or the plan's price now.
pub fn renewal_price(term: &Subscription, plan: &Plan) -> Money {
    match term.renewal_price_minor {
        Some(minor) => Money::new(minor, term.currency),
        None => plan.price(),
    }
}

/// Starts the term that follows `term`, at its end: the scheduled plan, else the automatic
/// renewal, else free. Renewal settings carry over; a price agreed for one plan doesn't carry to
/// another, and dropping to free switches auto-renew off.
pub(super) async fn hand_over(term: &Subscription, ends_at: Timestamp) -> laravel::Result<Subscription> {
    db::transaction(async |_| {
        let renewing = renewing_plan(term).await?;
        let (plan, renewal) = match term.next_plan_id {
            Some(next) => (Plan::find_or_fail(next).await?, None),
            None => match renewing {
                Some(plan) if term.renewal_payment != RenewalPayment::PayAhead => {
                    let renewal = renewal_order(term, &plan, ends_at).await?;
                    (plan, Some(renewal))
                }
                _ => (Plan::default_plan().await?, None),
            },
        };
        cancel_unpaid_renewals(term, ENDED_UNPAID).await?;

        let next = start_term(term.tenant_id, &plan, ends_at).await?;
        carry_renewal(term, &next, &plan).await?;
        let renewed = renewal.is_some();
        if let Some(mut order) = renewal {
            order.update().subscription_id(Some(next.id)).await?;
        }
        tracing::info!(
            tenant_id = %term.tenant_id,
            from_plan = %term.plan_id,
            to_plan = %plan.id,
            renewed,
            "A term ended and the next began"
        );

        Subscription::scoped(term.tenant_id).find_or_fail(next.id).await
    })
    .await
}

/// Copies `previous`'s renewal settings to `next`, a term on `plan`.
pub(super) async fn carry_renewal(previous: &Subscription, next: &Subscription, plan: &Plan) -> laravel::Result<()> {
    let same_plan = previous.plan_id == plan.id;
    next.clone()
        .update()
        .renews_automatically(previous.renews_automatically && !plan.is_default)
        .renewal_payment(previous.renewal_payment)
        .renewal_price_minor(previous.renewal_price_minor.filter(|_| same_plan))
        .await?;

    Ok(())
}

/// Records the automatic renewal of `term` on `plan`, billed monthly or waived.
async fn renewal_order(term: &Subscription, plan: &Plan, ends_at: Timestamp) -> laravel::Result<Order> {
    let price = renewal_price(term, plan);
    let (status, adjusted) = match term.renewal_payment {
        RenewalPayment::Waived => (OrderStatus::Waived, Some(0)),
        _ => (OrderStatus::ActiveUnpaid, None),
    };

    record_renewal(term, plan, price, status, adjusted, ends_at).await
}

/// Asks for the renewal of the organization's term, when it renews paying ahead and ends within
/// [`PAY_AHEAD_DAYS`]: a request awaiting payment that, once paid, schedules the same plan for
/// the next term. Asked once per term, and not while another plan request is open.
pub async fn prepare_renewal(tenant_id: Uuid) -> laravel::Result<Option<Order>> {
    let term = current_term(tenant_id).await?;
    let Some(plan) = renewing_plan(&term).await? else {
        return Ok(None);
    };
    let ends_at = term.ends_at.expect("a renewing term ends");
    let due = term.renewal_payment == RenewalPayment::PayAhead
        && ends_at <= laravel::now().plus(PAY_AHEAD_DAYS.days()).timestamp();
    if !due || request_open(tenant_id, OrderKind::Plan).await? || asked_for(&term).await? {
        return Ok(None);
    }

    let price = renewal_price(&term, &plan);
    let order = record_renewal(&term, &plan, price, OrderStatus::AwaitingPayment, None, ends_at).await?;

    Ok(Some(order))
}

/// Whether a renewal was already asked for `term` (made by the platform, so with no requester).
async fn asked_for(term: &Subscription) -> laravel::Result<bool> {
    Order::scoped(term.tenant_id)
        .filter(
            Order::subscription_id.eq(term.id)
                & Order::plan_id.eq(term.plan_id)
                & Order::requested_by_user_id.is_null()
                & Order::kind.eq(OrderKind::Plan),
        )
        .exists()
        .await
}

/// Cancels, with `reason`, a pay-ahead renewal of `term` still awaiting payment.
pub async fn cancel_unpaid_renewals(term: &Subscription, reason: &str) -> laravel::Result<()> {
    Order::scoped(term.tenant_id)
        .filter(
            Order::subscription_id.eq(term.id)
                & Order::requested_by_user_id.is_null()
                & Order::status.eq(OrderStatus::AwaitingPayment),
        )
        .update()
        .status(OrderStatus::Cancelled)
        .reason(Some(reason.to_string()))
        .await?;

    Ok(())
}

async fn record_renewal(
    term: &Subscription,
    plan: &Plan,
    price: Money,
    status: OrderStatus,
    adjusted: Option<i64>,
    starts_at: Timestamp,
) -> laravel::Result<Order> {
    let starts = starts_at.in_tz(super::TIMEZONE)?.date();
    let mut order = create!(Order {
        tenant_id: term.tenant_id,
        kind: OrderKind::Plan,
        status: status,
        plan_id: Some(plan.id),
        plan_change: Some(PlanChange::Downgrade),
        subscription_id: Some(term.id),
        amount_minor: price.minor,
        adjusted_amount_minor: adjusted,
        currency: price.currency,
        note: None::<String>,
        reason: None::<String>,
        requested_by_user_id: None::<Uuid>,
        decided_by_user_id: None::<Uuid>,
        decided_at: Some(laravel::now().timestamp()),
    })
    .await?;
    create!(OrderItem {
        order_id: order.id,
        description: format!("{}, renewed automatically for the term from {starts}", plan.name),
        plan_id: Some(plan.id),
        plan_workflow_top_up_id: None::<Uuid>,
        workflow_type: None::<WorkflowType>,
        workflows: None::<i64>,
        unit_price_minor: price.minor,
        amount_minor: price.minor,
        currency: price.currency,
    })
    .await?;
    if status == OrderStatus::AwaitingPayment {
        super::orders::apply_tax(&mut order).await?;
    }

    Ok(order)
}
