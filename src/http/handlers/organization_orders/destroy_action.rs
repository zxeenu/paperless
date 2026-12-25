use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::billing::CurrentPlan;
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Order, OrderStatus, TenantPolicy, User};

/// Withdraws a request still waiting for a decision. Needs `organization.manage`.
#[delete(
    path = "/organization/orders/{order}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Order>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    current: CurrentPlan,
    inertia: Inertia,
    Bound(order): Bound<Order>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;
    current.ensure_billing()?;

    let withdrawn = Order::scoped(order.tenant_id)
        .filter(Order::id.eq(order.id) & Order::status.eq(OrderStatus::Requested))
        .update()
        .status(OrderStatus::Cancelled)
        .await?;
    if withdrawn == 0 {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.onlyWaitingWithdrawn"));
    }

    Ok(inertia
        .flash("message", Message::info(crate::tr!("billing.requestWithdrawn")))
        .back())
}
