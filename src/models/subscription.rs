use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{Plan, Tenant, WorkflowType};
use crate::money::{Currency, Money};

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
    /// Renewed and billed monthly when it ends, without a request.
    #[default]
    pub renews_automatically: bool,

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
