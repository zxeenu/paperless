use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{Order, Tenant};
use crate::money::{Currency, Money};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    Open,
    Paid,
    /// Cancelled by a platform admin, with a reason; what it billed is waived.
    Void,
}

/// What an organization owes for requests approved to bill monthly, in one currency, with the
/// tax as charged. See `billing::invoices`.
#[tenant_owned]
#[model]
pub struct Invoice {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    /// In sequence across the platform, such as `INV-2027-0001`.
    pub number: String,
    pub period_starts_at: Timestamp,
    pub period_ends_at: Timestamp,
    pub currency: Currency,
    pub subtotal_minor: i64,
    pub tax_name: Option<String>,
    pub tax_rate: Option<String>,
    #[default]
    pub tax_minor: i64,
    pub total_minor: i64,
    pub issued_at: Timestamp,
    pub due_at: Timestamp,
    pub status: InvoiceStatus,
    /// Why it was voided.
    pub reason: Option<String>,
    pub decided_by_user_id: Option<uuid::Uuid>,
    pub decided_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[has_many]
    pub lines: HasMany<InvoiceLine>,
}

impl Invoice {
    pub fn subtotal(&self) -> Money {
        Money::new(self.subtotal_minor, self.currency)
    }

    pub fn tax(&self) -> Money {
        Money::new(self.tax_minor, self.currency)
    }

    pub fn total(&self) -> Money {
        Money::new(self.total_minor, self.currency)
    }

    /// Open past its due date.
    pub fn is_overdue(&self, now: Timestamp) -> bool {
        self.status == InvoiceStatus::Open && self.due_at < now
    }
}

/// A request an invoice bills for, as it was then.
#[model]
pub struct InvoiceLine {
    pub id: uuid::Uuid,
    pub invoice_id: uuid::Uuid,
    pub order_id: uuid::Uuid,
    pub description: String,
    pub amount_minor: i64,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub invoice: BelongsTo<Invoice>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
}

/// A billing reminder that went out, so it goes once: about an invoice or a term (`subject_id`),
/// and which (`kind`, such as `due_soon`). See `billing::notices`.
#[model]
pub struct BillingReminder {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub subject_id: uuid::Uuid,
    pub kind: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
