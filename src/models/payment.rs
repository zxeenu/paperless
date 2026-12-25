use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{Document, Order, Tenant};
use crate::money::{Currency, Money};

/// How a payment was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaymentProvider {
    /// A bank transfer, proven by the slip the organization uploads for review.
    BankSlip,
    /// Cash or a confirmed transfer a platform admin recorded.
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    /// The slip is on its way to storage, or being checked.
    Uploading,
    /// Waiting for a platform admin.
    InReview,
    Approved,
    Rejected,
}

#[tenant_owned]
#[model]
pub struct Payment {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    /// What it pays: an order, or an invoice.
    pub order_id: Option<uuid::Uuid>,
    pub invoice_id: Option<uuid::Uuid>,
    pub provider: PaymentProvider,
    pub status: PaymentStatus,
    pub amount_minor: i64,
    pub currency: Currency,
    pub document_id: Option<uuid::Uuid>,
    pub reference: Option<String>,
    pub submitted_by_user_id: Option<uuid::Uuid>,
    pub reviewed_by_user_id: Option<uuid::Uuid>,
    pub reviewed_at: Option<Timestamp>,
    /// Why it was rejected, which the organization sees.
    pub reason: Option<String>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
    #[belongs_to]
    pub document: BelongsTo<Option<Document>>,
}

impl Payment {
    pub fn amount(&self) -> Money {
        Money::new(self.amount_minor, self.currency)
    }
}
