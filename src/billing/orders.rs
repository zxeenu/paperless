//! Pricing what organizations ask for, and carrying out what platform admins approve.

use laravel::db;
use laravel::db::sqlx::types::uuid::Uuid;
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::time::Timestamp;

use super::{current_term, keep_workflow_limits, renewals, start_term};
use crate::models::{
    Order, OrderItem, OrderKind, OrderStatus, Payment, PaymentProvider, PaymentStatus, Plan, PlanChange, PlanWorkflow,
    PlanWorkflowTopUp, Subscription, SubscriptionWorkflow, User, WorkflowType,
};
use crate::money::Money;

const DAY_SECONDS: i64 = 24 * 60 * 60;

/// What moving to a plan would do and cost now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub change: PlanChange,
    pub amount: Money,
    /// For an upgrade, the whole days left in the term and in all of it, the amount's share.
    pub days: Option<(i64, i64)>,
    pub description: String,
}

/// Whole days from `from` to `to`, a part day counting as one.
fn days(from: Timestamp, to: Timestamp) -> i64 {
    let seconds = to.duration_since(from).as_secs().max(0);

    (seconds + DAY_SECONDS - 1) / DAY_SECONDS
}

/// What moving from `current` (the plan of `term`) to `target` would do at `now`:
/// - from a free or unlimited plan, or to one with a different term length or currency, a new
///   term starts at the plan's full price;
/// - to a dearer plan, the current term moves to it for the difference, prorated over the
///   whole days left;
/// - to a cheaper or equally priced one (the same plan renews), it takes over at the next term,
///   which is what's paid for, at the plan's full price.
pub fn quote_plan(term: &Subscription, current: &Plan, target: &Plan, now: Timestamp) -> Quote {
    let paid_term = !current.unlimited && term.price_minor > 0 && term.ends_at.is_some_and(|ends| ends > now);
    let comparable = current.interval == target.interval && term.currency == target.currency;

    if !paid_term || !comparable {
        return Quote {
            change: PlanChange::NewTerm,
            amount: target.price(),
            days: None,
            description: format!("{}, a new term from when it's approved", target.name),
        };
    }

    if target.price_minor > term.price_minor {
        let ends = term.ends_at.expect("a paid term ends");
        let left = days(now, ends);
        let whole = days(term.starts_at, ends).max(1);
        let difference = Money::new(target.price_minor - term.price_minor, term.currency);

        return Quote {
            change: PlanChange::Upgrade,
            amount: difference.prorate(left.min(whole), whole),
            days: Some((left.min(whole), whole)),
            description: format!(
                "Upgrade to {} for the {left} of {whole} days left in this term",
                target.name
            ),
        };
    }

    let description = if target.id == current.id {
        format!("Renew {} from the next term", target.name)
    } else {
        format!("{} from the next term", target.name)
    };

    Quote {
        change: PlanChange::Downgrade,
        amount: target.price(),
        days: None,
        description,
    }
}

/// Refuses (`409`) a request while another of the same kind waits for a decision or payment.
async fn ensure_none_open(tenant_id: Uuid, kind: OrderKind) -> laravel::Result<()> {
    if request_open(tenant_id, kind).await? {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.alreadyOpen"));
    }

    Ok(())
}

/// Asks for `plan`, priced against the organization's term now. One plan request may be open
/// at a time (`409`). Free needs no decision: it's scheduled for the next term at once, which
/// also switches auto-renew off and cancels a renewal waiting to be paid.
pub async fn request_plan(tenant_id: Uuid, plan: &Plan, by: &User, note: Option<String>) -> laravel::Result<Order> {
    let mut term = current_term(tenant_id).await?;
    if plan.is_default {
        renewals::cancel_unpaid_renewals(&term, "Free was chosen for the next term.").await?;
    }
    ensure_none_open(tenant_id, OrderKind::Plan).await?;

    let current = Plan::find_or_fail(term.plan_id).await?;
    let quote = if plan.is_default {
        Quote {
            change: PlanChange::Downgrade,
            amount: plan.price(),
            days: None,
            description: format!("{} from the next term", plan.name),
        }
    } else {
        quote_plan(&term, &current, plan, laravel::now().timestamp())
    };

    let mut order = db::transaction(async |_| {
        let order = create!(Order {
            tenant_id: tenant_id,
            kind: OrderKind::Plan,
            status: OrderStatus::Requested,
            plan_id: Some(plan.id),
            plan_change: Some(quote.change),
            subscription_id: Some(term.id),
            amount_minor: quote.amount.minor,
            adjusted_amount_minor: None::<i64>,
            currency: quote.amount.currency,
            note: note.clone(),
            reason: None::<String>,
            requested_by_user_id: Some(by.id),
            decided_by_user_id: None::<Uuid>,
            decided_at: None::<Timestamp>,
        })
        .await?;
        create!(OrderItem {
            order_id: order.id,
            description: quote.description.clone(),
            plan_id: Some(plan.id),
            plan_workflow_top_up_id: None::<Uuid>,
            workflow_type: None::<WorkflowType>,
            workflows: None::<i64>,
            unit_price_minor: quote.amount.minor,
            amount_minor: quote.amount.minor,
            currency: quote.amount.currency,
        })
        .await?;

        Ok(order)
    })
    .await?;

    if plan.is_default {
        term.update().renews_automatically(false).await?;
        // Boxed, as together these are too large for a thread's stack.
        Box::pin(decide(&mut order, OrderStatus::Waived, by, None, None)).await?;
    }

    Ok(order)
}

/// Asks for packs of extra workflows for the current term, each with how many. The packs must
/// be on sale for the organization's plan and in its currency (`422` otherwise); one top-up
/// request may be open at a time (`409`).
pub async fn request_top_up(
    tenant_id: Uuid,
    packs: &[(PlanWorkflowTopUp, i64)],
    by: &User,
    note: Option<String>,
) -> laravel::Result<Order> {
    ensure_none_open(tenant_id, OrderKind::TopUp).await?;

    let term = current_term(tenant_id).await?;
    let mut lines = Vec::new();
    let mut total = Money::zero(term.currency);
    for (pack, quantity) in packs {
        let workflow = PlanWorkflow::find_or_fail(pack.plan_workflow_id).await?;
        let Some((amount, sum)) = pack
            .price()
            .times(*quantity)
            .and_then(|amount| Some((amount, total.checked_add(amount)?)))
        else {
            laravel::abort!(
                StatusCode::UNPROCESSABLE_ENTITY,
                crate::tr!("billing.packsCantBePriced")
            );
        };
        total = sum;
        lines.push((pack, workflow.workflow_type, *quantity, amount));
    }

    db::transaction(async |_| {
        let order = create!(Order {
            tenant_id: tenant_id,
            kind: OrderKind::TopUp,
            status: OrderStatus::Requested,
            plan_id: None::<Uuid>,
            plan_change: None::<PlanChange>,
            subscription_id: Some(term.id),
            amount_minor: total.minor,
            adjusted_amount_minor: None::<i64>,
            currency: total.currency,
            note: note.clone(),
            reason: None::<String>,
            requested_by_user_id: Some(by.id),
            decided_by_user_id: None::<Uuid>,
            decided_at: None::<Timestamp>,
        })
        .await?;
        for (pack, kind, quantity, amount) in &lines {
            create!(OrderItem {
                order_id: order.id,
                description: format!("{} × {} {} workflows", quantity, pack.workflows, kind.label()),
                plan_id: None::<Uuid>,
                plan_workflow_top_up_id: Some(pack.id),
                workflow_type: Some(*kind),
                workflows: Some(pack.workflows),
                quantity: *quantity,
                unit_price_minor: pack.price_minor,
                amount_minor: amount.minor,
                currency: amount.currency,
            })
            .await?;
        }

        Ok(order)
    })
    .await
}

/// The extra workflows of each type bought for `term`, from its orders in effect.
pub async fn top_ups(term: &Subscription) -> laravel::Result<Vec<(WorkflowType, i64)>> {
    let orders = Order::scoped(term.tenant_id)
        .filter(
            Order::subscription_id.eq(term.id)
                & Order::kind.eq(OrderKind::TopUp)
                & Order::status.is_in(OrderStatus::FULFILLED),
        )
        .pluck(Order::id)
        .await?;
    let items = OrderItem::query()
        .filter(OrderItem::order_id.is_in(&orders))
        .get()
        .await?;

    Ok(WorkflowType::ALL
        .iter()
        .map(|&kind| {
            let extra = items
                .iter()
                .filter(|item| item.workflow_type == Some(kind))
                .map(|item| item.workflows.unwrap_or(0) * item.quantity)
                .sum();
            (kind, extra)
        })
        .filter(|(_, extra)| *extra > 0)
        .collect())
}

/// Puts an approved order into effect: a new term, an upgrade of the current one, a downgrade
/// waiting for the next, or packs for the current term. The only code that changes terms for an
/// order; call it in the transaction that records the decision.
pub async fn fulfil(order: &mut Order) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let mut term = current_term(order.tenant_id).await?;

    let applied_to = match order.kind {
        OrderKind::TopUp => term.id,
        OrderKind::Plan => {
            let plan = Plan::find_or_fail(order.plan_id.expect("a plan order names its plan")).await?;
            let change = order.plan_change.unwrap_or(PlanChange::NewTerm);

            if change != PlanChange::NewTerm && order.subscription_id != Some(term.id) {
                laravel::abort!(
                    StatusCode::CONFLICT,
                    "The organization's plan changed since this was asked for. Decline it, and they can ask again."
                );
            }

            match change {
                PlanChange::NewTerm => {
                    if term.ends_at.is_none_or(|ends| ends > now) {
                        term.update().ends_at(Some(now)).next_plan_id(None::<Uuid>).await?;
                    }
                    renewals::cancel_unpaid_renewals(&term, "The plan changed before the renewal was paid.").await?;
                    let next = start_term(order.tenant_id, &plan, now).await?;
                    renewals::carry_renewal(&term, &next, &plan).await?;
                    next.id
                }
                PlanChange::Upgrade => {
                    term.update()
                        .plan_id(plan.id)
                        .price_minor(plan.price_minor)
                        .max_seats(plan.max_seats)
                        .max_storage_bytes(plan.max_storage_bytes)
                        .next_plan_id(None::<Uuid>)
                        .await?;
                    SubscriptionWorkflow::query()
                        .filter(SubscriptionWorkflow::subscription_id.eq(term.id))
                        .delete()
                        .await?;
                    keep_workflow_limits(&term, &plan.workflows().get().await?).await?;
                    term.id
                }
                PlanChange::Downgrade => {
                    term.update().next_plan_id(Some(plan.id)).await?;
                    term.id
                }
            }
        }
    };

    order.update().subscription_id(Some(applied_to)).await?;

    Ok(())
}

/// Records a platform admin's decision on an open order, putting it into effect when it's
/// approved (`status` one of [`OrderStatus::FULFILLED`]). Refuses (`409`) an order already
/// decided, or a payment asked for on one already awaiting it.
pub async fn decide(
    order: &mut Order,
    status: OrderStatus,
    by: &User,
    reason: Option<String>,
    adjusted: Option<Money>,
) -> laravel::Result<()> {
    let allowed = match order.status {
        OrderStatus::Requested => status != OrderStatus::Requested && status != OrderStatus::Cancelled,
        OrderStatus::AwaitingPayment => {
            matches!(status, OrderStatus::Paid | OrderStatus::Waived | OrderStatus::Declined)
        }
        _ => false,
    };

    if !allowed {
        laravel::abort!(StatusCode::CONFLICT, "This request has already been decided.");
    }

    db::transaction(async |_| {
        let mut update = order
            .update()
            .status(status)
            .reason(reason.clone())
            .decided_by_user_id(Some(by.id))
            .decided_at(Some(laravel::now().timestamp()));
        if let Some(adjusted) = adjusted {
            update = update.adjusted_amount_minor(Some(adjusted.minor));
        }
        update.await?;
        // Paid for directly, it carries its tax; billed monthly, the invoice does.
        let charged_now = matches!(status, OrderStatus::Paid | OrderStatus::AwaitingPayment);
        if charged_now && (order.tax_name.is_none() || adjusted.is_some()) {
            apply_tax(order).await?;
        } else if !charged_now {
            order
                .update()
                .tax_name(None::<String>)
                .tax_rate(None::<String>)
                .tax_minor(0)
                .await?;
        }

        if OrderStatus::FULFILLED.contains(&status) {
            fulfil(order).await?;
        }
        if status == OrderStatus::Paid {
            record_manual_payment(order, by, order.total()).await?;
        }

        Ok(())
    })
    .await
}

/// Sets the tax on `order`'s amount as charged now, at the organization's rate.
pub async fn apply_tax(order: &mut Order) -> laravel::Result<()> {
    let charged = super::tax::charge(order.tenant_id, order.amount()).await?;
    order
        .update()
        .tax_name(charged.as_ref().map(|charged| charged.name.clone()))
        .tax_rate(charged.as_ref().map(|charged| charged.rate.clone()))
        .tax_minor(charged.map_or(0, |charged| charged.tax.minor))
        .await?;

    Ok(())
}

/// Records a payment made off the platform (cash, or a transfer seen elsewhere) when a platform
/// admin marks an order paid without an approved slip.
async fn record_manual_payment(order: &Order, by: &User, amount: Money) -> laravel::Result<()> {
    let approved = Payment::scoped(order.tenant_id)
        .filter(Payment::order_id.eq(Some(order.id)) & Payment::status.eq(PaymentStatus::Approved))
        .exists()
        .await?;
    if approved {
        return Ok(());
    }
    let now = laravel::now().timestamp();
    create!(Payment {
        tenant_id: order.tenant_id,
        order_id: Some(order.id),
        invoice_id: None::<Uuid>,
        provider: PaymentProvider::Manual,
        status: PaymentStatus::Approved,
        amount_minor: amount.minor,
        currency: amount.currency,
        document_id: None::<Uuid>,
        reference: None::<String>,
        submitted_by_user_id: Some(by.id),
        reviewed_by_user_id: Some(by.id),
        reviewed_at: Some(now),
        reason: None::<String>,
    })
    .await?;

    Ok(())
}

/// Whether a request of `kind` waits for a decision or payment; one may be open at a time.
pub async fn request_open(tenant_id: Uuid, kind: OrderKind) -> laravel::Result<bool> {
    Order::scoped(tenant_id)
        .filter(Order::kind.eq(kind) & Order::status.is_in([OrderStatus::Requested, OrderStatus::AwaitingPayment]))
        .exists()
        .await
}

/// When a given plan starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GivenFrom {
    /// A new term from now, ending the current one.
    Now,
    /// The next term, when the current one ends, as a downgrade is scheduled.
    TermEnd,
}

/// Gives an organization `plan`, decided at once as `status` would decide a request: waived or
/// marked paid (in effect now), billed monthly (in effect now, owed), or awaiting payment (in
/// effect once it's paid). It starts now or takes the next term, as `from` says; it's charged at
/// the plan's price unless `adjusted` says otherwise, and renews only if auto-renew is on.
pub async fn give_plan(
    tenant_id: Uuid,
    plan: &Plan,
    from: GivenFrom,
    status: OrderStatus,
    by: &User,
    reason: Option<String>,
    adjusted: Option<Money>,
) -> laravel::Result<Order> {
    let term = current_term(tenant_id).await?;
    let given = match (from, term.ends_at) {
        (GivenFrom::TermEnd, Some(ends_at)) => {
            format!(
                "{}, given for the term from {}",
                plan.name,
                ends_at.in_tz(super::TIMEZONE)?.date()
            )
        }
        _ => format!("{}, given", plan.name),
    };
    let (description, adjusted) = match status {
        OrderStatus::Waived => (
            format!("{given} with the payment waived"),
            Some(Money::zero(plan.currency)),
        ),
        _ => (given, adjusted),
    };
    let change = match from {
        GivenFrom::TermEnd if term.ends_at.is_some() => PlanChange::Downgrade,
        _ => PlanChange::NewTerm,
    };

    db::transaction(async |_| {
        let mut order = create!(Order {
            tenant_id: tenant_id,
            kind: OrderKind::Plan,
            status: OrderStatus::Requested,
            plan_id: Some(plan.id),
            plan_change: Some(change),
            subscription_id: Some(term.id),
            amount_minor: plan.price_minor,
            adjusted_amount_minor: None::<i64>,
            currency: plan.currency,
            note: None::<String>,
            reason: None::<String>,
            requested_by_user_id: Some(by.id),
            decided_by_user_id: None::<Uuid>,
            decided_at: None::<Timestamp>,
        })
        .await?;
        create!(OrderItem {
            order_id: order.id,
            description: description.clone(),
            plan_id: Some(plan.id),
            plan_workflow_top_up_id: None::<Uuid>,
            workflow_type: None::<WorkflowType>,
            workflows: None::<i64>,
            unit_price_minor: plan.price_minor,
            amount_minor: plan.price_minor,
            currency: plan.currency,
        })
        .await?;

        // Boxed, as together these are too large for a thread's stack.
        Box::pin(decide(&mut order, status, by, reason.clone(), adjusted)).await?;

        Ok(order)
    })
    .await
}
