//! What organizations ask for (a plan or packs of workflows), as they and platform admins see it.

pub mod destroy_action;
pub mod store_action;

use std::collections::HashMap;

use laravel::db::sqlx::types::uuid;
use serde::Serialize;

use crate::models::{
    Document, Invoice, Order, OrderItem, OrderKind, OrderStatus, Payment, PaymentProvider, PaymentStatus, Plan,
    PlanChange, WorkflowType,
};
use crate::money::Money;

/// A request and what was decided.
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrderSummary {
    pub id: uuid::Uuid,
    pub kind: OrderKind,
    pub status: OrderStatus,
    /// On a plan request: the plan asked for and how it changes the term.
    pub plan_name: Option<String>,
    pub plan_change: Option<PlanChange>,
    pub lines: Vec<OrderLine>,
    /// What it costs, as the reviewer set it if they did, such as `1,250.50 MVR`.
    pub amount: String,
    /// As worked out when asked for, when the reviewer changed it.
    pub original_amount: Option<String>,
    /// The tax on it, when it's paid for directly and taxed.
    pub tax: Option<TaxSummary>,
    /// What's paid for it directly: the amount and its tax.
    pub total: String,
    /// The invoice that bills it, when it's billed monthly.
    pub invoice_number: Option<String>,
    pub note: Option<String>,
    /// The reviewer's reason.
    pub reason: Option<String>,
    pub created_at: String,
    pub decided_at: Option<String>,
    /// Its payments, latest first.
    pub payments: Vec<PaymentSummary>,
}

/// The tax on a charge, as charged.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TaxSummary {
    pub name: String,
    /// A percentage, such as `8.00`.
    pub rate: String,
    pub amount: String,
}

impl TaxSummary {
    pub fn of(name: Option<String>, rate: Option<String>, amount: Money) -> Option<Self> {
        Some(Self {
            name: name?,
            rate: rate?,
            amount: amount.to_string(),
        })
    }
}

/// A try at paying for a request or an invoice.
#[derive(Serialize, schemars::JsonSchema)]
pub struct PaymentSummary {
    pub id: uuid::Uuid,
    pub provider: PaymentProvider,
    pub status: PaymentStatus,
    pub amount: String,
    pub reference: Option<String>,
    /// Why it was rejected.
    pub reason: Option<String>,
    /// The slip's file name, on a bank slip.
    pub filename: Option<String>,
    pub created_at: String,
}

/// A line of a request as it was asked for.
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrderLine {
    /// In English, for the platform and invoices.
    pub description: String,
    /// On a pack: its workflow type, how many workflows one adds, and how many were asked for.
    pub workflow_type: Option<WorkflowType>,
    pub workflows: Option<i64>,
    pub quantity: i64,
    pub amount: String,
}

/// `orders` with their lines and plans, in the order given.
pub async fn summaries(orders: Vec<Order>) -> laravel::Result<Vec<OrderSummary>> {
    let ids: Vec<_> = orders.iter().map(|order| order.id).collect();
    let mut lines: HashMap<uuid::Uuid, Vec<OrderItem>> = HashMap::new();
    for item in OrderItem::query()
        .filter(OrderItem::order_id.is_in(&ids))
        .order_by(OrderItem::created_at.asc())
        .get()
        .await?
    {
        lines.entry(item.order_id).or_default().push(item);
    }
    let mut payments: HashMap<uuid::Uuid, Vec<Payment>> = HashMap::new();
    // Read with the orders just loaded, which may be any organization's on the platform's page.
    for payment in Payment::unscoped()
        .filter(Payment::order_id.is_in(&ids))
        .order_by(Payment::created_at.desc())
        .get()
        .await?
    {
        if let Some(order_id) = payment.order_id {
            payments.entry(order_id).or_default().push(payment);
        }
    }
    let filenames = slip_filenames(payments.values().flatten()).await?;
    let invoice_ids: Vec<_> = orders.iter().filter_map(|order| order.invoice_id).collect();
    // The invoices of the orders just loaded.
    let invoices: HashMap<_, _> = Invoice::unscoped()
        .filter(Invoice::id.is_in(&invoice_ids))
        .get()
        .await?
        .into_iter()
        .map(|invoice| (invoice.id, invoice.number))
        .collect();
    let plan_ids: Vec<_> = orders.iter().filter_map(|order| order.plan_id).collect();
    let plans: HashMap<_, _> = Plan::query()
        .filter(Plan::id.is_in(&plan_ids))
        .get()
        .await?
        .into_iter()
        .map(|plan| (plan.id, plan.name))
        .collect();

    Ok(orders
        .into_iter()
        .map(|order| {
            let amount = order.amount();
            OrderSummary {
                id: order.id,
                kind: order.kind,
                status: order.status,
                plan_name: order.plan_id.and_then(|id| plans.get(&id).cloned()),
                plan_change: order.plan_change,
                lines: lines
                    .remove(&order.id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|item| OrderLine {
                        amount: Money::new(item.amount_minor, item.currency).to_string(),
                        description: item.description,
                        workflow_type: item.workflow_type,
                        workflows: item.workflows,
                        quantity: item.quantity,
                    })
                    .collect(),
                amount: amount.to_string(),
                original_amount: order
                    .adjusted_amount_minor
                    .filter(|adjusted| *adjusted != order.amount_minor)
                    .map(|_| Money::new(order.amount_minor, order.currency).to_string()),
                tax: TaxSummary::of(order.tax_name.clone(), order.tax_rate.clone(), order.tax()),
                total: order.total().to_string(),
                invoice_number: order.invoice_id.and_then(|id| invoices.get(&id).cloned()),
                note: order.note,
                reason: order.reason,
                created_at: order.created_at.to_string(),
                decided_at: order.decided_at.map(|at| at.to_string()),
                payments: payments
                    .remove(&order.id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|payment| PaymentSummary::of(payment, &filenames))
                    .collect(),
            }
        })
        .collect())
}

impl PaymentSummary {
    pub fn of(payment: Payment, filenames: &HashMap<uuid::Uuid, String>) -> Self {
        Self {
            id: payment.id,
            provider: payment.provider,
            status: payment.status,
            amount: payment.amount().to_string(),
            filename: payment.document_id.and_then(|id| filenames.get(&id).cloned()),
            reference: payment.reference,
            reason: payment.reason,
            created_at: payment.created_at.to_string(),
        }
    }
}

/// The file names of `payments`' slips, by document.
pub async fn slip_filenames<'a>(
    payments: impl IntoIterator<Item = &'a Payment>,
) -> laravel::Result<HashMap<uuid::Uuid, String>> {
    let slip_ids: Vec<_> = payments.into_iter().filter_map(|payment| payment.document_id).collect();
    // The slips of payments already loaded.
    Ok(Document::unscoped()
        .filter(Document::id.is_in(&slip_ids))
        .get()
        .await?
        .into_iter()
        .map(|document| (document.id, document.original_filename))
        .collect())
}
