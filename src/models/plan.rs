use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::WorkflowType;
use crate::money::{Currency, Money};

/// How long one term of a plan lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanInterval {
    Month,
    Year,
}

/// What organizations may subscribe to: a price per term and what it allows. See
/// `docs/billing-design.md`.
#[model]
pub struct Plan {
    pub id: uuid::Uuid,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub price_minor: i64,
    pub currency: Currency,
    /// `None` on unlimited plans, whose terms never end.
    pub interval: Option<PlanInterval>,
    /// `None` means no limit.
    pub max_seats: Option<i64>,
    /// `None` means no limit.
    pub max_storage_bytes: Option<i64>,
    /// No limits, every workflow type, no price and no end; only platform admins give it.
    #[default]
    pub unlimited: bool,
    /// The plan every organization starts on and falls back to. Exactly one is.
    #[default]
    pub is_default: bool,
    /// Offered only to the organizations in `plan_tenants`, and not shown publicly.
    #[default]
    pub private: bool,
    /// Archived plans stay on the terms that have them, but can't be chosen for new ones.
    pub archived_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub workflows: HasMany<PlanWorkflow>,
}

impl Plan {
    /// The free plan every organization starts on.
    pub async fn default_plan() -> laravel::Result<Plan> {
        Plan::query().filter(Plan::is_default.eq(true)).first_or_fail().await
    }

    /// The plans `tenant_id` may ask for, cheapest first: not archived, not Unlimited (which is
    /// only given), and either public or private to it.
    pub async fn offered_to(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Plan>> {
        let private = PlanTenant::query()
            .filter(PlanTenant::tenant_id.eq(tenant_id))
            .pluck(PlanTenant::plan_id)
            .await?;

        Plan::query()
            .filter(
                Plan::archived_at.is_null()
                    & Plan::unlimited.eq(false)
                    & (Plan::private.eq(false) | Plan::id.is_in(&private)),
            )
            .order_by(Plan::price_minor.asc())
            .get()
            .await
    }

    /// Whether `tenant_id` may ask for this plan.
    pub async fn is_offered_to(&self, tenant_id: uuid::Uuid) -> laravel::Result<bool> {
        if self.archived_at.is_some() || self.unlimited {
            return Ok(false);
        }
        if !self.private {
            return Ok(true);
        }

        PlanTenant::query()
            .filter(PlanTenant::plan_id.eq(self.id) & PlanTenant::tenant_id.eq(tenant_id))
            .exists()
            .await
    }

    pub fn price(&self) -> Money {
        Money::new(self.price_minor, self.currency)
    }
}

/// An organization a private plan is offered to.
#[model]
pub struct PlanTenant {
    pub id: uuid::Uuid,
    pub plan_id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A workflow type a plan includes, with how many may be started per term. A type a plan has
/// no row for isn't available on it.
#[model]
pub struct PlanWorkflow {
    pub id: uuid::Uuid,
    pub plan_id: uuid::Uuid,
    pub workflow_type: WorkflowType,
    /// `None` means no limit.
    pub max_per_term: Option<i64>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub plan: BelongsTo<Plan>,
    #[has_many]
    pub top_ups: HasMany<PlanWorkflowTopUp>,
}

/// A pack of extra workflows of one type, for the current term, that organizations on the plan
/// may buy.
#[model]
pub struct PlanWorkflowTopUp {
    pub id: uuid::Uuid,
    pub plan_workflow_id: uuid::Uuid,
    /// How many workflows one pack adds.
    pub workflows: i64,
    pub price_minor: i64,
    pub currency: Currency,
    /// Archived packs stay on past requests, but can't be bought any more.
    pub archived_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub plan_workflow: BelongsTo<PlanWorkflow>,
}

impl PlanWorkflowTopUp {
    pub fn price(&self) -> Money {
        Money::new(self.price_minor, self.currency)
    }
}
