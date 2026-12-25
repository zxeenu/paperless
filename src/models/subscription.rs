use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{Plan, Tenant, WorkflowType};
use crate::money::{Currency, Money};

/// How an automatic renewal is paid for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenewalPayment {
    /// It renews at once, owed on the monthly invoice.
    BillMonthly,
    /// Asked for 7 days before the end; unpaid by then, the organization drops to free.
    #[default]
    PayAhead,
    /// It renews at once, with nothing owed.
    Waived,
}

/// One term of an organization on a plan. It keeps the price and limits the plan had when it
/// started; see `billing::limits` for how they combine with the plan's current ones.
#[tenant_owned]
#[model]
pub struct Subscription {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub plan_id: uuid::Uuid,
    pub starts_at: Timestamp,
    /// `None` on unlimited plans, which never end.
    pub ends_at: Option<Timestamp>,
    pub price_minor: i64,
    pub currency: Currency,
    pub max_seats: Option<i64>,
    pub max_storage_bytes: Option<i64>,
    /// A downgrade waiting for the next term.
    pub next_plan_id: Option<uuid::Uuid>,
    /// Renewed when it ends, without a request, as `renewal_payment` says.
    #[default]
    pub renews_automatically: bool,
    #[default]
    pub renewal_payment: RenewalPayment,
    /// A price agreed for renewing; `None` for the plan's price on the day.
    pub renewal_price_minor: Option<i64>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub plan: BelongsTo<Plan>,
    #[has_many]
    pub workflows: HasMany<SubscriptionWorkflow>,
}

impl Subscription {
    pub fn price(&self) -> Money {
        Money::new(self.price_minor, self.currency)
    }
}

/// A workflow type's limit as the term's plan had it when the term started.
#[model]
pub struct SubscriptionWorkflow {
    pub id: uuid::Uuid,
    pub subscription_id: uuid::Uuid,
    pub workflow_type: WorkflowType,
    /// `None` means no limit.
    pub max_per_term: Option<i64>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub subscription: BelongsTo<Subscription>,
}

/// A usage warning sent to an organization's admins for a term: `limit_name` (`seats`,
/// `storage`, or a workflow type's name) reached `threshold` percent. See `billing::warnings`.
#[model]
pub struct UsageWarning {
    pub id: uuid::Uuid,
    pub subscription_id: uuid::Uuid,
    pub limit_name: String,
    pub threshold: i32,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub subscription: BelongsTo<Subscription>,
}
