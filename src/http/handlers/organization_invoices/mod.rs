//! Invoices for what organizations were approved to be billed monthly, as they and platform
//! admins see them.

use std::collections::HashMap;

use laravel::db::sqlx::types::uuid;
use serde::Serialize;

use crate::http::handlers::organization_orders::{PaymentSummary, TaxSummary, slip_filenames};
use crate::models::{Invoice, InvoiceLine, InvoiceStatus, Payment};
use crate::money::Money;

#[derive(Serialize, schemars::JsonSchema)]
pub struct InvoiceSummary {
    pub id: uuid::Uuid,
    pub number: String,
    pub status: InvoiceStatus,
    /// Open past its due date.
    pub overdue: bool,
    pub period_starts_at: String,
    pub period_ends_at: String,
    pub lines: Vec<InvoiceLineSummary>,
    pub subtotal: String,
    pub tax: Option<TaxSummary>,
    pub total: String,
    pub issued_at: String,
    pub due_at: String,
    /// Why it was voided.
    pub reason: Option<String>,
    /// Its payments, latest first.
    pub payments: Vec<PaymentSummary>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct InvoiceLineSummary {
    /// The request it bills.
    pub order_id: uuid::Uuid,
    pub description: String,
    pub amount: String,
}

/// `invoices` with their lines and payments, in the order given.
pub async fn invoice_summaries(invoices: Vec<Invoice>) -> laravel::Result<Vec<InvoiceSummary>> {
    let now = laravel::now().timestamp();
    let ids: Vec<_> = invoices.iter().map(|invoice| invoice.id).collect();
    let mut lines: HashMap<uuid::Uuid, Vec<InvoiceLine>> = HashMap::new();
    for line in InvoiceLine::query()
        .filter(InvoiceLine::invoice_id.is_in(&ids))
        .order_by(InvoiceLine::created_at.asc())
        .get()
        .await?
    {
        lines.entry(line.invoice_id).or_default().push(line);
    }
    // Read with the invoices just loaded, which may be any organization's on the platform's page.
    let all_payments = Payment::unscoped()
        .filter(Payment::invoice_id.is_in(&ids))
        .order_by(Payment::created_at.desc())
        .get()
        .await?;
    let filenames = slip_filenames(&all_payments).await?;
    let mut payments: HashMap<uuid::Uuid, Vec<Payment>> = HashMap::new();
    for payment in all_payments {
        if let Some(invoice_id) = payment.invoice_id {
            payments.entry(invoice_id).or_default().push(payment);
        }
    }

    Ok(invoices
        .into_iter()
        .map(|invoice| InvoiceSummary {
            overdue: invoice.is_overdue(now),
            tax: TaxSummary::of(invoice.tax_name.clone(), invoice.tax_rate.clone(), invoice.tax()),
            subtotal: invoice.subtotal().to_string(),
            total: invoice.total().to_string(),
            lines: lines
                .remove(&invoice.id)
                .unwrap_or_default()
                .into_iter()
                .map(|line| InvoiceLineSummary {
                    order_id: line.order_id,
                    amount: Money::new(line.amount_minor, invoice.currency).to_string(),
                    description: line.description,
                })
                .collect(),
            payments: payments
                .remove(&invoice.id)
                .unwrap_or_default()
                .into_iter()
                .map(|payment| PaymentSummary::of(payment, &filenames))
                .collect(),
            id: invoice.id,
            number: invoice.number,
            status: invoice.status,
            period_starts_at: invoice.period_starts_at.to_string(),
            period_ends_at: invoice.period_ends_at.to_string(),
            issued_at: invoice.issued_at.to_string(),
            due_at: invoice.due_at.to_string(),
            reason: invoice.reason,
        })
        .collect())
}
