use std::collections::HashMap;

use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::organization_invoices::{InvoiceSummary, invoice_summaries};
use crate::http::handlers::organization_orders::{OrderSummary, summaries};
use crate::models::{Invoice, InvoiceStatus, Order, OrderStatus, Plan, Tenant, User};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformBillingPageProps {
    pub title: String,
    /// Waiting for a decision or a payment, oldest first.
    pub open: Vec<PlatformOrder>,
    /// The latest decided or withdrawn.
    pub decided: Vec<PlatformOrder>,
    /// Open invoices, soonest due first, then the latest settled.
    pub invoices: Vec<PlatformInvoice>,
    /// Every organization, by name, to issue an invoice to now.
    pub tenant_options: Vec<BillingTenantOption>,
    /// The plan organizations fall back to, for dropping one to it.
    pub default_plan_id: Option<uuid::Uuid>,
    /// Whether every organization's invoices can be issued at once: locally only.
    pub can_issue_invoices: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformInvoice {
    pub tenant_id: uuid::Uuid,
    pub tenant_name: String,
    #[serde(flatten)]
    pub invoice: InvoiceSummary,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct BillingTenantOption {
    pub id: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformOrder {
    pub tenant_id: uuid::Uuid,
    pub tenant_name: String,
    pub requested_by: Option<String>,
    pub decided_by: Option<String>,
    #[serde(flatten)]
    pub order: OrderSummary,
}

/// Requests from every organization (those waiting on a platform admin, then the latest decided)
/// and their invoices.
#[get(path = "/platform/billing", group = Platform, props = PlatformBillingPageProps)]
pub async fn handler() -> laravel::Result<Page> {
    let open_statuses = [OrderStatus::Requested, OrderStatus::AwaitingPayment];
    // Across organizations, on the platform's own page.
    let open = Order::unscoped()
        .filter(Order::status.is_in(open_statuses))
        .order_by(Order::created_at.asc())
        .get()
        .await?;
    // Across organizations, on the platform's own page.
    let decided = Order::unscoped()
        .filter(Order::status.is_not_in(open_statuses))
        .order_by(Order::updated_at.desc())
        .limit(30)
        .get()
        .await?;

    // Across organizations, on the platform's own page.
    let mut invoices = Invoice::unscoped()
        .filter(Invoice::status.eq(InvoiceStatus::Open))
        .order_by(Invoice::due_at.asc())
        .get()
        .await?;
    // Across organizations, on the platform's own page.
    invoices.extend(
        Invoice::unscoped()
            .filter(Invoice::status.ne(InvoiceStatus::Open))
            .order_by(Invoice::updated_at.desc())
            .limit(30)
            .get()
            .await?,
    );
    let tenants = Tenant::query().order_by(Tenant::name.asc()).get().await?;
    let names: HashMap<_, _> = tenants.iter().map(|tenant| (tenant.id, tenant.name.clone())).collect();
    let invoice_tenants: Vec<_> = invoices.iter().map(|invoice| invoice.tenant_id).collect();

    Ok(inertia::render(
        "Platform/Billing/Index",
        PlatformBillingPageProps {
            title: "Billing".to_string(),
            open: with_names(open).await?,
            decided: with_names(decided).await?,
            invoices: invoice_summaries(invoices)
                .await?
                .into_iter()
                .zip(invoice_tenants)
                .map(|(invoice, tenant_id)| PlatformInvoice {
                    tenant_name: names.get(&tenant_id).cloned().unwrap_or_default(),
                    tenant_id,
                    invoice,
                })
                .collect(),
            tenant_options: tenants
                .into_iter()
                .map(|tenant| BillingTenantOption {
                    id: tenant.id,
                    name: tenant.name,
                })
                .collect(),
            default_plan_id: Plan::query()
                .filter(Plan::is_default.eq(true))
                .pluck(Plan::id)
                .await?
                .into_iter()
                .next(),
            can_issue_invoices: crate::http::handlers::platform::tenant_term_ends::allowed(),
        },
    ))
}

/// `orders` with their organization's name and who asked and decided.
pub async fn with_names(orders: Vec<Order>) -> laravel::Result<Vec<PlatformOrder>> {
    let tenant_ids: Vec<_> = orders.iter().map(|order| order.tenant_id).collect();
    let tenants: HashMap<_, _> = Tenant::query()
        .filter(Tenant::id.is_in(&tenant_ids))
        .get()
        .await?
        .into_iter()
        .map(|tenant| (tenant.id, tenant.name))
        .collect();
    let user_ids: Vec<_> = orders
        .iter()
        .flat_map(|order| [order.requested_by_user_id, order.decided_by_user_id])
        .flatten()
        .collect();
    let users: HashMap<_, _> = User::query()
        .filter(User::id.is_in(&user_ids))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect();
    let people: Vec<_> = orders
        .iter()
        .map(|order| {
            let name = |id: Option<uuid::Uuid>| id.and_then(|id| users.get(&id).cloned());
            (
                order.tenant_id,
                name(order.requested_by_user_id),
                name(order.decided_by_user_id),
            )
        })
        .collect();

    Ok(summaries(orders)
        .await?
        .into_iter()
        .zip(people)
        .map(|(order, (tenant_id, requested_by, decided_by))| PlatformOrder {
            tenant_name: tenants.get(&tenant_id).cloned().unwrap_or_default(),
            tenant_id,
            requested_by,
            decided_by,
            order,
        })
        .collect())
}
