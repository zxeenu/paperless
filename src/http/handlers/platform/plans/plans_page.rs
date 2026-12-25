use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{
    Plan, PlanInterval, PlanTenant, PlanWorkflow, PlanWorkflowTopUp, Subscription, Tenant, WorkflowType,
};
use crate::money::Currency;

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformPlansPageProps {
    pub title: String,
    /// The default plan first, then by name; archived ones last.
    pub plans: Vec<PlanItem>,
    pub workflow_types: Vec<WorkflowTypeOption>,
    pub currencies: Vec<Currency>,
    /// Every organization, by name, to offer private plans to.
    pub tenant_options: Vec<PlanTenantOption>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlanTenantOption {
    pub id: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlanItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub description: Option<String>,
    /// For the form, such as `1250.50`.
    pub price: String,
    /// For showing, such as `1,250.50 MVR`.
    pub price_label: String,
    pub currency: Currency,
    pub interval: Option<PlanInterval>,
    pub max_seats: Option<i64>,
    pub max_storage_bytes: Option<i64>,
    pub unlimited: bool,
    pub is_default: bool,
    pub private: bool,
    /// The organizations a private plan is offered to.
    pub tenant_ids: Vec<uuid::Uuid>,
    pub archived: bool,
    /// Organizations whose term in force is on this plan.
    pub organizations: u64,
    pub workflows: Vec<PlanWorkflowItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlanWorkflowItem {
    pub id: uuid::Uuid,
    pub workflow_type: WorkflowType,
    pub label: String,
    pub max_per_term: Option<i64>,
    /// The packs on sale, smallest first.
    pub top_ups: Vec<TopUpItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TopUpItem {
    pub id: uuid::Uuid,
    pub workflows: i64,
    pub price_label: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowTypeOption {
    pub value: WorkflowType,
    pub label: String,
}

/// The plans organizations may subscribe to, for platform admins to set up.
#[get(path = "/platform/plans", group = Platform, props = PlatformPlansPageProps)]
pub async fn handler() -> laravel::Result<Page> {
    let mut plans = Plan::query().order_by(Plan::name.asc()).get().await?;
    plans.sort_by_key(|plan| (!plan.is_default, plan.archived_at.is_some()));

    let workflows = PlanWorkflow::query().get().await?;
    let top_ups = PlanWorkflowTopUp::query()
        .filter(PlanWorkflowTopUp::archived_at.is_null())
        .order_by(PlanWorkflowTopUp::workflows.asc())
        .get()
        .await?;
    let offers = PlanTenant::query().get().await?;
    let tenant_options = Tenant::query()
        .order_by(Tenant::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|tenant| PlanTenantOption {
            id: tenant.id,
            name: tenant.name,
        })
        .collect();
    let now = laravel::now().timestamp();
    // Terms of every organization, to count who's on each plan.
    let terms = Subscription::unscoped()
        .filter(Subscription::starts_at.le(now))
        .order_by(Subscription::starts_at.desc())
        .get()
        .await?;
    let mut counted = std::collections::HashSet::new();
    let current: Vec<uuid::Uuid> = terms
        .into_iter()
        .filter(|term| counted.insert(term.tenant_id))
        .map(|term| term.plan_id)
        .collect();

    let plans = plans
        .into_iter()
        .map(|plan| PlanItem {
            id: plan.id,
            price: plan.price().plain(),
            price_label: plan.price().to_string(),
            currency: plan.currency,
            interval: plan.interval,
            max_seats: plan.max_seats,
            max_storage_bytes: plan.max_storage_bytes,
            unlimited: plan.unlimited,
            is_default: plan.is_default,
            private: plan.private,
            tenant_ids: offers
                .iter()
                .filter(|offer| offer.plan_id == plan.id)
                .map(|offer| offer.tenant_id)
                .collect(),
            archived: plan.archived_at.is_some(),
            organizations: current.iter().filter(|plan_id| **plan_id == plan.id).count() as u64,
            workflows: WorkflowType::ALL
                .iter()
                .filter_map(|kind| {
                    workflows
                        .iter()
                        .find(|row| row.plan_id == plan.id && row.workflow_type == *kind)
                })
                .map(|row| PlanWorkflowItem {
                    id: row.id,
                    workflow_type: row.workflow_type,
                    label: row.workflow_type.label().to_string(),
                    max_per_term: row.max_per_term,
                    top_ups: top_ups
                        .iter()
                        .filter(|pack| pack.plan_workflow_id == row.id)
                        .map(|pack| TopUpItem {
                            id: pack.id,
                            workflows: pack.workflows,
                            price_label: pack.price().to_string(),
                        })
                        .collect(),
                })
                .collect(),
            name: plan.name,
            description: plan.description,
        })
        .collect();

    Ok(inertia::render(
        "Platform/Plans/Index",
        PlatformPlansPageProps {
            title: "Plans".to_string(),
            plans,
            workflow_types: WorkflowType::ALL
                .iter()
                .map(|&value| WorkflowTypeOption {
                    value,
                    label: value.label().to_string(),
                })
                .collect(),
            currencies: Currency::ALL.to_vec(),
            tenant_options,
        },
    ))
}
