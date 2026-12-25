use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::billing::{self, CurrentPlan};
use crate::http::handlers::organization::plan_page::{TermDetails, UsageDetails, term_details, usage_details};
use crate::http::handlers::organization_invoices::invoice_summaries;
use crate::http::handlers::platform::TenantOption;
use crate::http::handlers::platform::billing::index_page::{PlatformInvoice, PlatformOrder, with_names};
use crate::http::handlers::platform::tenants::index_page::{PlanOption, PlatformTenantPlan, plan_options, tenant_plan};
use crate::models::{Invoice, Order, OrderStatus, Plan, Tenant};

/// Requests waiting on a platform admin or on payment.
const OPEN: [OrderStatus; 2] = [OrderStatus::Requested, OrderStatus::AwaitingPayment];

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantPlanPageProps {
    pub title: String,
    pub tenant: TenantOption,
    /// Whether billing is on; while it's off, nothing is limited or billed.
    pub billing_enabled: bool,
    pub term: TermDetails,
    /// The term as the plan and renewal forms change it.
    pub plan: PlatformTenantPlan,
    pub usage: UsageDetails,
    /// Its requests, those waiting first, then the latest.
    pub orders: Vec<PlatformOrder>,
    /// Its invoices, latest first.
    pub invoices: Vec<PlatformInvoice>,
    /// The plans it may be moved to, Unlimited included.
    pub plan_options: Vec<PlanOption>,
    /// The plan organizations fall back to, for dropping it to it.
    pub default_plan_id: Option<uuid::Uuid>,
    /// Whether its term can be ended early, to try renewals: locally only.
    pub can_end_terms: bool,
}

/// One organization's plan for platform admins: its term and what follows, what it uses, and its
/// requests, invoices and payments, with what can be done about each.
#[get(
    path = "/platform/tenants/{tenant}/plan",
    group = Platform,
    props = PlatformTenantPlanPageProps,
    responses(StatusCode::OK, StatusCode::NOT_FOUND)
)]
pub async fn handler(Bound(tenant): Bound<Tenant>) -> laravel::Result<Page> {
    let CurrentPlan { term, plan, limits, .. } = CurrentPlan::load(tenant.id).await?;
    let usage = billing::usage(tenant.id, &term).await?;
    let plans = Plan::query().order_by(Plan::price_minor.asc()).get().await?;

    let mut orders = Order::scoped(tenant.id)
        .filter(Order::status.is_in(OPEN))
        .order_by(Order::created_at.asc())
        .get()
        .await?;
    orders.extend(
        Order::scoped(tenant.id)
            .filter(Order::status.is_not_in(OPEN))
            .order_by(Order::updated_at.desc())
            .limit(30)
            .get()
            .await?,
    );
    let invoices = invoice_summaries(
        Invoice::scoped(tenant.id)
            .order_by(Invoice::issued_at.desc())
            .limit(24)
            .get()
            .await?,
    )
    .await?
    .into_iter()
    .map(|invoice| PlatformInvoice {
        tenant_id: tenant.id,
        tenant_name: tenant.name.clone(),
        invoice,
    })
    .collect();

    Ok(inertia::render(
        "Platform/Tenants/Plan",
        PlatformTenantPlanPageProps {
            title: format!("{} · Plan", tenant.name),
            billing_enabled: billing::enabled().await?,
            term: term_details(&term, &plan, limits.unlimited, &usage).await?,
            plan: tenant_plan(&term, &plans),
            usage: usage_details(&usage, &limits),
            orders: with_names(orders).await?,
            invoices,
            default_plan_id: plans.iter().find(|plan| plan.is_default).map(|plan| plan.id),
            plan_options: plan_options(plans),
            can_end_terms: crate::http::handlers::platform::tenant_term_ends::allowed(),
            tenant: TenantOption::from(&tenant),
        },
    ))
}
