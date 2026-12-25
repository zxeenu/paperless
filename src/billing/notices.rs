//! Telling people about billing: organization admins of decisions, payments, invoices and terms
//! ending, with reminders sent once each; the ops group's Billing topic of what waits for review.
//! A notice that fails is logged and never fails what it's about. See `docs/billing-design.md`
//! §11.

use laravel::db::sqlx::types::uuid::Uuid;
use laravel::model::create;
use laravel::time::{Dates as _, Timestamp, ToSpan};

use super::{TIMEZONE, renewals};
use crate::config::domains::Domains;
use crate::http::handlers::organization::plan_page;
use crate::i18n::Text;
use crate::models::{
    BillingReminder, Invoice, InvoiceStatus, NotificationType, Order, OrderItem, OrderKind, OrderStatus, Payment,
    PermissionName, Plan, Subscription, Tenant, User,
};
use crate::notifications::{Notification, notify};
use crate::telegram::{self, OpsTopic, escape};

/// How long before its due date an invoice is reminded of.
const DUE_SOON_DAYS: i64 = 3;
/// How many times an overdue invoice is reminded of, a week apart.
const OVERDUE_REMINDERS: i64 = 4;
/// How long before a term ends its admins are reminded, in days.
const TERM_ENDING_DAYS: [i64; 2] = [7, 1];

/// Logs a failed notice instead of failing what it's about.
async fn quietly(what: &str, tenant_id: Uuid, notice: impl Future<Output = laravel::Result<()>>) {
    if let Err(error) = Box::pin(notice).await {
        tracing::warn!(%tenant_id, %error, "Couldn't send the billing notice: {what}");
    }
}

/// Sends `notification` to whoever manages the organization.
async fn tell_admins(tenant_id: Uuid, notification: Notification) -> laravel::Result<()> {
    let admins: Vec<_> = User::holding(tenant_id, PermissionName::ManageOrganization)
        .await?
        .into_iter()
        .map(|admin| admin.id)
        .collect();

    notify(tenant_id, &admins, notification).await
}

fn notification(r#type: NotificationType, title: Text, body: Text) -> Notification {
    Notification {
        r#type,
        title,
        body,
        path: Some(plan_page::path()),
    }
}

/// A day as the organization reads it, such as `2027-02-15`.
fn day(at: Timestamp) -> String {
    at.in_tz(TIMEZONE)
        .map(|local| local.date().to_string())
        .unwrap_or_else(|_| at.to_string())
}

/// What an order asks for, as its lines say.
async fn described(order: &Order) -> laravel::Result<String> {
    Ok(OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .pluck(OrderItem::description)
        .await?
        .join("; "))
}

/// A platform admin decided a request, or gave a plan.
pub async fn request_decided(order: &Order) {
    quietly("request decided", order.tenant_id, async {
        let what = described(order).await?;
        let (title, body) = match order.status {
            OrderStatus::AwaitingPayment => (
                crate::text!("notifications.paymentNeeded"),
                crate::text!(
                    "notifications.paymentNeededBody",
                    what = what,
                    amount = order.total().to_string()
                ),
            ),
            OrderStatus::Declined => (
                crate::text!("notifications.requestDeclined"),
                match &order.reason {
                    Some(reason) => crate::text!("notifications.requestDeclinedBody", what = what, reason = reason),
                    None => crate::text!("notifications.requestDeclinedNoReason", what = what),
                },
            ),
            OrderStatus::ActiveUnpaid => (
                crate::text!("notifications.requestApproved"),
                crate::text!("notifications.approvedBilledMonthly", what = what),
            ),
            OrderStatus::Waived => (
                crate::text!("notifications.requestApproved"),
                crate::text!("notifications.approvedWaived", what = what),
            ),
            OrderStatus::Paid => (
                crate::text!("notifications.requestApproved"),
                crate::text!("notifications.approvedPaid", what = what),
            ),
            OrderStatus::Requested | OrderStatus::Cancelled => return Ok(()),
        };

        tell_admins(
            order.tenant_id,
            notification(NotificationType::RequestDecided, title, body),
        )
        .await
    })
    .await;
}

/// A transfer slip for a request or an invoice was approved or, with `reason`, rejected.
pub async fn payment_reviewed(payment: &Payment, approved: bool, reason: Option<&str>) {
    quietly("payment reviewed", payment.tenant_id, async {
        let what = match (payment.order_id, payment.invoice_id) {
            (Some(order_id), _) => described(&Order::scoped(payment.tenant_id).find_or_fail(order_id).await?).await?,
            (_, Some(invoice_id)) => {
                Invoice::scoped(payment.tenant_id)
                    .find_or_fail(invoice_id)
                    .await?
                    .number
            }
            _ => String::new(),
        };
        let (title, body) = if approved {
            (
                crate::text!("notifications.paymentApproved"),
                crate::text!(
                    "notifications.paymentApprovedBody",
                    amount = payment.amount().to_string(),
                    what = what
                ),
            )
        } else {
            (
                crate::text!("notifications.slipRejected"),
                crate::text!(
                    "notifications.slipRejectedBody",
                    what = what,
                    reason = reason.unwrap_or_default()
                ),
            )
        };

        tell_admins(
            payment.tenant_id,
            notification(NotificationType::PaymentReviewed, title, body),
        )
        .await
    })
    .await;
}

/// An invoice was issued (`Open`), marked paid or, with `reason`, voided.
pub async fn invoice_changed(invoice: &Invoice, status: InvoiceStatus, reason: Option<&str>) {
    quietly("invoice", invoice.tenant_id, async {
        let number = invoice.number.clone();
        let total = invoice.total().to_string();
        let (r#type, title, body) = match status {
            InvoiceStatus::Open => (
                NotificationType::Invoice,
                crate::text!("notifications.invoiceIssued", number = number),
                crate::text!(
                    "notifications.invoiceIssuedBody",
                    amount = total,
                    due = day(invoice.due_at)
                ),
            ),
            InvoiceStatus::Paid => (
                NotificationType::PaymentReviewed,
                crate::text!("notifications.invoicePaid", number = number),
                crate::text!("notifications.invoicePaidBody", amount = total),
            ),
            InvoiceStatus::Void => (
                NotificationType::Invoice,
                crate::text!("notifications.invoiceVoided", number = number),
                crate::text!("notifications.invoiceVoidedBody", reason = reason.unwrap_or_default()),
            ),
        };

        tell_admins(invoice.tenant_id, notification(r#type, title, body)).await
    })
    .await;
}

/// Sends each reminder `kind` about `subject_id` once: records it first, so two runs can't both
/// send it.
async fn remind_once(tenant_id: Uuid, subject_id: Uuid, kind: &str, notice: Notification) -> laravel::Result<()> {
    let sent = BillingReminder::query()
        .filter(BillingReminder::subject_id.eq(subject_id) & BillingReminder::kind.eq(kind))
        .exists()
        .await?;
    if sent {
        return Ok(());
    }
    create!(BillingReminder {
        tenant_id: tenant_id,
        subject_id: subject_id,
        kind: kind,
    })
    .await?;

    tell_admins(tenant_id, notice).await
}

/// The reminders due for `tenant` now: invoices due soon or overdue, and a term ending without a
/// renewal it has paid for. The hourly job runs it after renewals, so a pay-ahead renewal asked
/// for today is already there.
pub async fn send_reminders(tenant: &Tenant, term: &Subscription) {
    quietly("reminders", tenant.id, async {
        remind_of_invoices(tenant.id).await?;
        remind_of_term_end(term).await
    })
    .await;
}

async fn remind_of_invoices(tenant_id: Uuid) -> laravel::Result<()> {
    let now = laravel::now();
    let invoices = Invoice::scoped(tenant_id)
        .filter(Invoice::status.eq(InvoiceStatus::Open))
        .get()
        .await?;

    for invoice in invoices {
        let (number, amount, due) = (invoice.number.clone(), invoice.total().to_string(), day(invoice.due_at));
        let overdue_from = invoice.due_at.in_tz(TIMEZONE)?.plus(1.day()).timestamp();
        if now.timestamp() >= overdue_from {
            let weeks = (now.timestamp().as_second() - overdue_from.as_second()) / (7 * 24 * 60 * 60);
            let reminder = (weeks + 1).min(OVERDUE_REMINDERS);
            remind_once(
                tenant_id,
                invoice.id,
                &format!("overdue_{reminder}"),
                notification(
                    NotificationType::Invoice,
                    crate::text!("notifications.invoiceOverdue", number = number),
                    crate::text!("notifications.invoiceOverdueBody", amount = amount, due = due),
                ),
            )
            .await?;
        } else if now.plus(DUE_SOON_DAYS.days()).timestamp() >= invoice.due_at {
            remind_once(
                tenant_id,
                invoice.id,
                "due_soon",
                notification(
                    NotificationType::Invoice,
                    crate::text!("notifications.invoiceDueSoon", number = number),
                    crate::text!("notifications.invoiceDueSoonBody", amount = amount, due = due),
                ),
            )
            .await?;
        }
    }

    Ok(())
}

async fn remind_of_term_end(term: &Subscription) -> laravel::Result<()> {
    let Some(ends_at) = term.ends_at else {
        return Ok(());
    };
    let now = laravel::now();
    if ends_at <= now.timestamp() {
        return Ok(());
    }
    let Some(days) = TERM_ENDING_DAYS
        .into_iter()
        .filter(|days| now.plus(days.days()).timestamp() >= ends_at)
        .min()
    else {
        return Ok(());
    };
    let plan = Plan::find_or_fail(term.plan_id).await?;
    if plan.is_default {
        return Ok(());
    }

    let unpaid_renewal = Order::scoped(term.tenant_id)
        .filter(
            Order::subscription_id.eq(term.id)
                & Order::kind.eq(OrderKind::Plan)
                & Order::status.eq(OrderStatus::AwaitingPayment)
                & Order::requested_by_user_id.is_null(),
        )
        .first()
        .await?;
    let ends = day(ends_at);
    let notice = if let Some(renewal) = unpaid_renewal {
        notification(
            NotificationType::TermEnding,
            crate::text!("notifications.payToRenew", plan = plan.name),
            crate::text!(
                "notifications.payToRenewBody",
                plan = plan.name,
                ends = ends,
                amount = renewal.total().to_string()
            ),
        )
    } else if days == TERM_ENDING_DAYS[0] && drops_to_free(term).await? {
        notification(
            NotificationType::TermEnding,
            crate::text!("notifications.planEnds", ends = ends),
            crate::text!("notifications.planEndsBody", plan = plan.name),
        )
    } else {
        return Ok(());
    };

    remind_once(term.tenant_id, term.id, &format!("term_ending_{days}"), notice).await
}

/// Whether the organization moves to the free plan when `term` ends: nothing else is scheduled
/// and it doesn't renew on its own.
async fn drops_to_free(term: &Subscription) -> laravel::Result<bool> {
    match term.next_plan_id {
        Some(next) => Ok(Plan::find_or_fail(next).await?.is_default),
        None => Ok(renewals::renewing_plan(term).await?.is_none()),
    }
}

/// Tells the ops group's Billing topic of something waiting for a platform admin.
async fn tell_ops(tenant_id: Uuid, headline: &str, detail: String) {
    quietly("ops billing post", tenant_id, async {
        let tenant = Tenant::find_or_fail(tenant_id).await?;
        let platform = laravel::config().section::<Domains>().platform.clone();
        let link = format!(
            "https://{platform}{}",
            crate::http::handlers::platform::billing::index_page::path()
        );
        let html = format!(
            "💳 <b>{headline}</b>\n{}: {}\n<a href=\"{}\">Billing</a>",
            escape(&tenant.name),
            escape(&detail),
            escape(&link)
        );

        telegram::post_to_ops(OpsTopic::Billing, &html).await
    })
    .await;
}

/// A request is waiting for a decision.
pub async fn request_waiting(order: &Order) {
    let what = described(order).await.unwrap_or_default();
    tell_ops(order.tenant_id, "New request", format!("{what}, {}", order.amount())).await;
}

/// A transfer slip is waiting for review.
pub async fn slip_waiting(payment: &Payment) {
    let what = match payment.invoice_id {
        Some(invoice_id) => Invoice::scoped(payment.tenant_id)
            .find(invoice_id)
            .await
            .ok()
            .flatten()
            .map(|invoice| invoice.number)
            .unwrap_or_default(),
        None => match payment.order_id {
            Some(order_id) => match Order::scoped(payment.tenant_id).find(order_id).await {
                Ok(Some(order)) => described(&order).await.unwrap_or_default(),
                _ => String::new(),
            },
            None => String::new(),
        },
    };
    tell_ops(
        payment.tenant_id,
        "Transfer slip to review",
        format!("{what}, {}", payment.amount()),
    )
    .await;
}
