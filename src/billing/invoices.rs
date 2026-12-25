//! Monthly invoices: what organizations owe for requests approved to bill monthly, with the tax
//! as charged. See `docs/billing-design.md` §9.

use laravel::db;
use laravel::db::sqlx::types::uuid::Uuid;
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::time::{Dates as _, Timestamp, ToSpan, civil};

use super::{TIMEZONE, tax};
use crate::models::{
    Invoice, InvoiceLine, InvoiceStatus, Order, OrderItem, OrderStatus, Payment, PaymentProvider, PaymentStatus,
    Tenant, User,
};
use crate::money::{Currency, Money};

/// How long after it's issued an invoice is due.
pub const DUE_AFTER_DAYS: i64 = 14;

/// When the month that `at` falls in starts, in [`TIMEZONE`].
pub fn month_start(at: Timestamp) -> laravel::Result<Timestamp> {
    let local = at.in_tz(TIMEZONE)?;
    let first = civil::date(local.year(), local.month(), 1).at(0, 0, 0, 0);

    Ok(first.in_tz(TIMEZONE)?.timestamp())
}

/// Bills `tenant` for what it was approved to be billed monthly before this month began. The
/// hourly job runs it, so invoices go out on the 1st, and never twice for a request.
pub async fn issue_monthly(tenant: &Tenant) -> laravel::Result<Vec<Invoice>> {
    let this_month = month_start(laravel::now().timestamp())?;
    let last_month = month_start(this_month.in_tz(TIMEZONE)?.minus(1.day()).timestamp())?;

    issue(tenant, last_month, this_month).await
}

/// Bills `tenant` for what it was approved to be billed monthly by `up_to` and isn't on an
/// invoice yet: one invoice per currency, for the period from `from`. Nothing owed, no invoice.
pub async fn issue(tenant: &Tenant, from: Timestamp, up_to: Timestamp) -> laravel::Result<Vec<Invoice>> {
    let owed = Order::scoped(tenant.id)
        .filter(Order::status.eq(OrderStatus::ActiveUnpaid) & Order::invoice_id.is_null() & Order::decided_at.le(up_to))
        .order_by(Order::decided_at.asc())
        .get()
        .await?;

    let mut issued = Vec::new();
    for currency in Currency::ALL {
        let orders: Vec<&Order> = owed.iter().filter(|order| order.currency == currency).collect();
        if !orders.is_empty() {
            issued.push(Box::pin(issue_in(tenant, currency, &orders, from, up_to)).await?);
        }
    }
    for invoice in &issued {
        super::notices::invoice_changed(invoice, InvoiceStatus::Open, None).await;
    }

    Ok(issued)
}

async fn issue_in(
    tenant: &Tenant,
    currency: Currency,
    orders: &[&Order],
    from: Timestamp,
    up_to: Timestamp,
) -> laravel::Result<Invoice> {
    let now = laravel::now().timestamp();
    let subtotal = Money::new(orders.iter().map(|order| order.amount().minor).sum(), currency);
    let rate = tax::rate_for(tenant, now).await?;
    let tax = rate.as_ref().map_or(Money::zero(currency), |rate| rate.on(subtotal));
    let starts = orders
        .iter()
        .filter_map(|order| order.decided_at)
        .min()
        .map_or(from, |first| first.min(from));

    db::transaction(async |_| {
        let invoice = create!(Invoice {
            tenant_id: tenant.id,
            number: next_number(now).await?,
            period_starts_at: starts,
            period_ends_at: up_to,
            currency: currency,
            subtotal_minor: subtotal.minor,
            tax_name: rate.as_ref().map(|rate| rate.name.clone()),
            tax_rate: rate.as_ref().map(|rate| rate.rate.clone()),
            tax_minor: tax.minor,
            total_minor: subtotal.minor + tax.minor,
            issued_at: now,
            due_at: laravel::now().plus(DUE_AFTER_DAYS.days()).timestamp(),
            status: InvoiceStatus::Open,
            reason: None::<String>,
            decided_by_user_id: None::<Uuid>,
            decided_at: None::<Timestamp>,
        })
        .await?;

        for order in orders {
            let description = OrderItem::query()
                .filter(OrderItem::order_id.eq(order.id))
                .pluck(OrderItem::description)
                .await?
                .join("; ");
            create!(InvoiceLine {
                invoice_id: invoice.id,
                order_id: order.id,
                description: description,
                amount_minor: order.amount().minor,
            })
            .await?;
            let billed = Order::scoped(tenant.id)
                .filter(Order::id.eq(order.id) & Order::invoice_id.is_null())
                .update()
                .invoice_id(Some(invoice.id))
                .await?;
            if billed == 0 {
                laravel::abort!(StatusCode::CONFLICT, "A request was billed twice at once.");
            }
        }

        Ok(invoice)
    })
    .await
}

/// The next number in the year's sequence, such as `INV-2027-0001`.
async fn next_number(now: Timestamp) -> laravel::Result<String> {
    let year = now.in_tz(TIMEZONE)?.year();
    let prefix = format!("INV-{year}-");
    // Numbers run across every organization.
    let numbers = Invoice::unscoped()
        .filter(Invoice::number.starts_with(&prefix))
        .pluck(Invoice::number)
        .await?;
    let last = numbers
        .iter()
        .filter_map(|number| number.strip_prefix(&prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);

    Ok(format!("{prefix}{:04}", last + 1))
}

/// Settles an open invoice: `Paid` marks what it billed paid, recording a payment made off the
/// platform unless a slip was approved; `Void`, with a reason, waives it. Refuses (`409`) an
/// invoice already settled.
pub async fn settle(
    invoice: &Invoice,
    status: InvoiceStatus,
    by: &User,
    reason: Option<String>,
) -> laravel::Result<()> {
    let orders_become = match status {
        InvoiceStatus::Paid => OrderStatus::Paid,
        InvoiceStatus::Void => OrderStatus::Waived,
        InvoiceStatus::Open => laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, "Choose paid or void."),
    };

    db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let settled = Invoice::scoped(invoice.tenant_id)
            .filter(Invoice::id.eq(invoice.id) & Invoice::status.eq(InvoiceStatus::Open))
            .update()
            .status(status)
            .reason(reason.clone())
            .decided_by_user_id(Some(by.id))
            .decided_at(Some(now))
            .await?;
        if settled == 0 {
            laravel::abort!(StatusCode::CONFLICT, "This invoice has already been settled.");
        }
        Order::scoped(invoice.tenant_id)
            .filter(Order::invoice_id.eq(invoice.id) & Order::status.eq(OrderStatus::ActiveUnpaid))
            .update()
            .status(orders_become)
            .await?;

        let slip_approved = Payment::scoped(invoice.tenant_id)
            .filter(Payment::invoice_id.eq(invoice.id) & Payment::status.eq(PaymentStatus::Approved))
            .exists()
            .await?;
        if status == InvoiceStatus::Paid && !slip_approved {
            create!(Payment {
                tenant_id: invoice.tenant_id,
                order_id: None::<Uuid>,
                invoice_id: Some(invoice.id),
                provider: PaymentProvider::Manual,
                status: PaymentStatus::Approved,
                amount_minor: invoice.total_minor,
                currency: invoice.currency,
                document_id: None::<Uuid>,
                reference: None::<String>,
                submitted_by_user_id: Some(by.id),
                reviewed_by_user_id: Some(by.id),
                reviewed_at: Some(now),
                reason: None::<String>,
            })
            .await?;
        }

        Ok(())
    })
    .await
}
