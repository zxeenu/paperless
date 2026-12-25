use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{Plan, Tenant, WorkflowType};
use crate::money::{Currency, Money};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderKind {
    /// A plan: a new one, an upgrade or a downgrade.
    Plan,
    /// Packs of extra workflows for the current term.
    TopUp,
}

/// Where an order stands. See `docs/billing-design.md` §7.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    /// Waiting for a platform admin to decide.
    Requested,
    /// Payment was asked for; nothing changes until it's paid.
    AwaitingPayment,
    /// Approved and in effect, to be billed monthly.
    ActiveUnpaid,
    /// Paid and in effect.
    Paid,
    /// Approved and in effect, never billed.
    Waived,
    Declined,
    /// Withdrawn by the organization before a decision.
    Cancelled,
}

impl OrderStatus {
    /// The statuses of orders that are in effect.
    pub const FULFILLED: [OrderStatus; 3] = [OrderStatus::ActiveUnpaid, OrderStatus::Paid, OrderStatus::Waived];

    /// Still waiting on someone: a decision, or a payment.
    pub fn is_open(self) -> bool {
        matches!(self, OrderStatus::Requested | OrderStatus::AwaitingPayment)
    }
}

/// How a plan order changes the organization's term.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanChange {
    /// A new term starts on the plan, at its full price.
    NewTerm,
    /// The current term moves to the bigger plan, for the prorated difference.
    Upgrade,
    /// The plan takes over at the next term.
    Downgrade,
}

/// Something an organization asked for, and what was decided.
#[tenant_owned]
#[model]
pub struct Order {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub kind: OrderKind,
    pub status: OrderStatus,
    pub plan_id: Option<uuid::Uuid>,
    pub plan_change: Option<PlanChange>,
    /// The term it was priced against, then the one it changed.
    pub subscription_id: Option<uuid::Uuid>,
    pub amount_minor: i64,
    /// The reviewer's amount, when they changed it.
    pub adjusted_amount_minor: Option<i64>,
    pub currency: Currency,
    /// The tax on a request paid for directly, as charged: its name and rate, and the amount.
    pub tax_name: Option<String>,
    pub tax_rate: Option<String>,
    #[default]
    pub tax_minor: i64,
    /// The invoice that bills it, when it's billed monthly.
    pub invoice_id: Option<uuid::Uuid>,
    /// From whoever asked.
    pub note: Option<String>,
    /// The reviewer's reason.
    pub reason: Option<String>,
    pub requested_by_user_id: Option<uuid::Uuid>,
    pub decided_by_user_id: Option<uuid::Uuid>,
    pub decided_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub plan: BelongsTo<Option<Plan>>,
    #[has_many]
    pub items: HasMany<OrderItem>,
}

impl Order {
    /// What it costs: the reviewer's amount if they set one, else as worked out.
    pub fn amount(&self) -> Money {
        Money::new(self.adjusted_amount_minor.unwrap_or(self.amount_minor), self.currency)
    }

    pub fn tax(&self) -> Money {
        Money::new(self.tax_minor, self.currency)
    }

    /// What's paid for it directly: the amount and its tax.
    pub fn total(&self) -> Money {
        Money::new(self.amount().minor + self.tax_minor, self.currency)
    }
}

/// A line of an order, kept as it was when ordered.
#[model]
pub struct OrderItem {
    pub id: uuid::Uuid,
    pub order_id: uuid::Uuid,
    pub description: String,
    pub plan_id: Option<uuid::Uuid>,
    pub plan_workflow_top_up_id: Option<uuid::Uuid>,
    pub workflow_type: Option<WorkflowType>,
    /// How many workflows one pack adds.
    pub workflows: Option<i64>,
    #[default]
    pub quantity: i64,
    pub unit_price_minor: i64,
    pub amount_minor: i64,
    pub currency: Currency,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}
