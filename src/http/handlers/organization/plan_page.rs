use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::billing::{self, CurrentPlan, Limits};
use crate::http::handlers::organization_invoices::{InvoiceSummary, invoice_summaries};
use crate::http::handlers::organization_orders::{OrderSummary, summaries};
use crate::models::{
    DynamicPlatformConfig, Invoice, Order, OrderKind, Plan, PlanChange, PlanInterval, PlanWorkflow, PlanWorkflowTopUp,
    PlatformConfigKey, RenewalPayment, Subscription, TenantPolicy, User, WorkflowType,
};
use crate::tenancy::CurrentTenant;

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationPlanPageProps {
    pub title: String,
    pub term: TermDetails,
    pub usage: UsageDetails,
    /// Plans the organization may ask for, with what moving to each would do now. Empty on the
    /// Unlimited plan.
    pub plans: Vec<PlanOption>,
    /// Packs of extra workflows on sale for this term.
    pub packs: Vec<PackOption>,
    /// Its requests, latest first.
    pub orders: Vec<OrderSummary>,
    /// Whether a plan request, or a top-up request, already waits for a decision or payment.
    pub plan_request_open: bool,
    pub top_up_request_open: bool,
    /// How to pay by bank transfer, as the platform wrote it, for requests awaiting payment.
    pub bank_details: Option<String>,
    /// Its invoices, latest first.
    pub invoices: Vec<InvoiceSummary>,
    /// The tax added to its prices, when the platform charges tax.
    pub tax: Option<TaxNote>,
}

/// The tax an organization's prices carry: prices are shown before it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TaxNote {
    pub name: String,
    /// A percentage, such as `8.00`.
    pub rate: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TermDetails {
    pub plan_name: String,
    pub description: Option<String>,
    pub unlimited: bool,
    /// What the term cost, such as `300.00 MVR`.
    pub price: String,
    pub free: bool,
    pub interval: Option<PlanInterval>,
    pub starts_at: String,
    /// Empty on the Unlimited plan, which never ends.
    pub ends_at: Option<String>,
    /// What takes over when the term ends; empty on terms that never end.
    pub next_term: Option<NextTerm>,
}

/// The term that follows the current one: the plan a change scheduled, or else the free plan.
#[derive(Serialize, schemars::JsonSchema)]
pub struct NextTerm {
    pub plan_name: String,
    /// Whether it was asked for (a downgrade, or renewing), rather than the fall back to free.
    pub scheduled: bool,
    /// How it's paid for when the term renews by itself.
    pub renews: Option<RenewalPayment>,
    /// Its price for a term, such as `300.00 MVR`.
    pub price: String,
    pub free: bool,
    pub interval: Option<PlanInterval>,
    pub starts_at: String,
    pub max_seats: Option<i64>,
    pub max_storage_bytes: Option<i64>,
    pub workflows: Vec<WorkflowLimit>,
    /// Whether the organization uses more seats or storage today than it allows.
    pub over_seats: bool,
    pub over_storage: bool,
}

/// What's used against what the term allows; a `limit` of `None` means no limit.
#[derive(Serialize, schemars::JsonSchema)]
pub struct Meter {
    pub used: i64,
    pub limit: Option<i64>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowMeter {
    pub workflow_type: WorkflowType,
    pub used: i64,
    /// Packs bought for the term included.
    pub limit: Option<i64>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UsageDetails {
    /// Members and open invitations.
    pub seats: Meter,
    pub storage_bytes: Meter,
    /// The workflow types available, with starts this term.
    pub workflows: Vec<WorkflowMeter>,
    /// Documents uploaded this term, and documents kept: counted, never limited.
    pub uploads: i64,
    pub documents: i64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowLimit {
    pub workflow_type: WorkflowType,
    pub limit: Option<i64>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlanOption {
    pub id: uuid::Uuid,
    pub name: String,
    pub description: Option<String>,
    /// Its price for a term, such as `300.00 MVR`.
    pub price: String,
    pub interval: Option<PlanInterval>,
    pub max_seats: Option<i64>,
    pub max_storage_bytes: Option<i64>,
    pub workflows: Vec<WorkflowLimit>,
    /// Whether it's the plan the organization is on, which it may renew.
    pub current: bool,
    /// The free plan: choosing it needs no decision, and stops automatic renewal.
    pub free: bool,
    pub change: PlanChange,
    /// What moving to it costs now.
    pub amount: String,
    /// On an upgrade, the whole days left in the term and in all of it, which the amount is
    /// prorated over.
    pub days_left: Option<i64>,
    pub term_days: Option<i64>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PackOption {
    pub id: uuid::Uuid,
    pub workflow_type: WorkflowType,
    /// How many workflows one pack adds.
    pub workflows: i64,
    pub price: String,
}

/// The organization's plan, what it uses of it, and its requests for another plan or for more
/// workflows. Needs `organization.manage`, and billing on.
#[get(
    path = "/organization/plan",
    group = Web,
    props = OrganizationPlanPageProps,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    current: CurrentPlan,
) -> laravel::Result<Page> {
    user.authorize(TenantPolicy::manage, ()).await?;
    current.ensure_billing()?;
    let CurrentPlan { term, plan, limits, .. } = current;
    let usage = billing::usage(tenant.id, &term).await?;
    let now = laravel::now().timestamp();

    let mut plans = Vec::new();
    if !limits.unlimited {
        let offered = Plan::offered_to(tenant.id).await?;
        for option in offered {
            let renewable = term.ends_at.is_some() && plan.price_minor > 0;
            if option.id == plan.id && !renewable {
                continue;
            }
            let quote = billing::quote_plan(&term, &plan, &option, now);
            let workflows = option
                .workflows()
                .get()
                .await?
                .into_iter()
                .map(|row| WorkflowLimit {
                    workflow_type: row.workflow_type,
                    limit: row.max_per_term,
                })
                .collect();
            plans.push(PlanOption {
                current: option.id == plan.id,
                free: option.is_default,
                price: option.price().to_string(),
                id: option.id,
                name: option.name,
                description: option.description,
                interval: option.interval,
                max_seats: option.max_seats,
                max_storage_bytes: option.max_storage_bytes,
                workflows,
                change: quote.change,
                amount: quote.amount.to_string(),
                days_left: quote.days.map(|(left, _)| left),
                term_days: quote.days.map(|(_, whole)| whole),
            });
        }
    }

    let orders = Order::scoped(tenant.id)
        .order_by(Order::created_at.desc())
        .limit(20)
        .get()
        .await?;
    let open = |kind| orders.iter().any(|order| order.kind == kind && order.status.is_open());
    let plan_request_open = open(OrderKind::Plan);
    let top_up_request_open = open(OrderKind::TopUp);

    Ok(inertia::render(
        "Organization/Plan",
        OrganizationPlanPageProps {
            title: "Plan".to_string(),
            packs: packs(&plan, &limits, term.currency).await?,
            term: term_details(&term, &plan, limits.unlimited, &usage).await?,
            usage: usage_details(&usage, &limits),
            plans,
            orders: summaries(orders).await?,
            invoices: invoice_summaries(
                Invoice::scoped(tenant.id)
                    .order_by(Invoice::issued_at.desc())
                    .limit(24)
                    .get()
                    .await?,
            )
            .await?,
            tax: billing::tax::rate_for(&tenant, laravel::now().timestamp())
                .await?
                .map(|rate| TaxNote {
                    name: rate.name,
                    rate: rate.rate,
                }),
            plan_request_open,
            top_up_request_open,
            bank_details: DynamicPlatformConfig::text(PlatformConfigKey::BankDetails)
                .await?
                .filter(|details| !details.trim().is_empty()),
        },
    ))
}

/// The term, and what follows it, as the Plan pages show it.
pub async fn term_details(
    term: &Subscription,
    plan: &Plan,
    unlimited: bool,
    usage: &billing::Usage,
) -> laravel::Result<TermDetails> {
    let next_term = match term.ends_at {
        Some(ends_at) => {
            let renewing = billing::renewals::renewing_plan(term).await?;
            let renews = renewing.as_ref().map(|_| term.renewal_payment);
            let next = match (term.next_plan_id, renewing) {
                (Some(id), _) => Plan::find_or_fail(id).await?,
                (None, Some(plan)) => plan,
                (None, None) => Plan::default_plan().await?,
            };
            let price = match renews {
                Some(_) => billing::renewals::renewal_price(term, &next),
                None => next.price(),
            };
            let workflows = next
                .workflows()
                .get()
                .await?
                .into_iter()
                .map(|row| WorkflowLimit {
                    workflow_type: row.workflow_type,
                    limit: row.max_per_term,
                })
                .collect();
            Some(NextTerm {
                scheduled: term.next_plan_id.is_some(),
                renews,
                price: price.to_string(),
                free: price.minor == 0,
                interval: next.interval,
                starts_at: ends_at.to_string(),
                over_seats: next.max_seats.is_some_and(|max| usage.seats > max),
                over_storage: next.max_storage_bytes.is_some_and(|max| usage.storage_bytes > max),
                max_seats: next.max_seats,
                max_storage_bytes: next.max_storage_bytes,
                workflows,
                plan_name: next.name,
            })
        }
        None => None,
    };

    Ok(TermDetails {
        plan_name: plan.name.clone(),
        description: plan.description.clone(),
        unlimited,
        price: crate::money::Money::new(term.price_minor, term.currency).to_string(),
        free: term.price_minor == 0,
        interval: plan.interval,
        starts_at: term.starts_at.to_string(),
        ends_at: term.ends_at.map(|at| at.to_string()),
        next_term,
    })
}

/// What the organization uses of what the term allows, as the Plan pages show it.
pub fn usage_details(usage: &billing::Usage, limits: &Limits) -> UsageDetails {
    UsageDetails {
        seats: Meter {
            used: usage.seats,
            limit: limits.seats,
        },
        storage_bytes: Meter {
            used: usage.storage_bytes,
            limit: limits.storage_bytes,
        },
        workflows: limits
            .workflows
            .iter()
            .map(|&(workflow_type, limit)| WorkflowMeter {
                workflow_type,
                used: usage
                    .workflows
                    .iter()
                    .find(|(kind, _)| *kind == workflow_type)
                    .map_or(0, |(_, used)| *used),
                limit,
            })
            .collect(),
        uploads: usage.uploads,
        documents: usage.documents,
    }
}

/// The packs on sale for `plan`'s workflow types that have a limit this term.
async fn packs(plan: &Plan, limits: &Limits, currency: crate::money::Currency) -> laravel::Result<Vec<PackOption>> {
    let workflows: Vec<PlanWorkflow> = plan.workflows().get().await?;
    let ids: Vec<_> = workflows.iter().map(|row| row.id).collect();
    let packs = PlanWorkflowTopUp::query()
        .filter(
            PlanWorkflowTopUp::plan_workflow_id.is_in(&ids)
                & PlanWorkflowTopUp::archived_at.is_null()
                & PlanWorkflowTopUp::currency.eq(currency),
        )
        .order_by(PlanWorkflowTopUp::workflows.asc())
        .get()
        .await?;

    Ok(packs
        .into_iter()
        .filter_map(|pack| {
            let kind = workflows
                .iter()
                .find(|row| row.id == pack.plan_workflow_id)?
                .workflow_type;
            matches!(limits.workflow(kind), Some(Some(_))).then(|| PackOption {
                price: pack.price().to_string(),
                id: pack.id,
                workflow_type: kind,
                workflows: pack.workflows,
            })
        })
        .collect())
}
