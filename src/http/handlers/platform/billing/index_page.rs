use std::collections::HashMap;

use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::organization_orders::{OrderSummary, summaries};
use crate::models::{Order, OrderStatus, Tenant, User};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformBillingPageProps {
    pub title: String,
    /// Waiting for a decision or a payment, oldest first.
    pub open: Vec<PlatformOrder>,
    /// The latest decided or withdrawn.
    pub decided: Vec<PlatformOrder>,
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

/// Requests from every organization: those waiting on a platform admin, then the latest decided.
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

    Ok(inertia::render(
        "Platform/Billing/Index",
        PlatformBillingPageProps {
            title: "Billing".to_string(),
            open: with_names(open).await?,
            decided: with_names(decided).await?,
        },
    ))
}

async fn with_names(orders: Vec<Order>) -> laravel::Result<Vec<PlatformOrder>> {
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
