use laravel::http::Json;
use route_macros::get;
use serde::Serialize;

use crate::models::{Order, OrderStatus, Payment, PaymentStatus};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformNavigation {
    /// Requests waiting for a decision and transfer slips waiting for review, in every
    /// organization: the count beside Billing.
    pub billing_waiting: u64,
}

/// What waits for a platform admin, for the sidebar.
#[get(path = "/platform/navigation", group = Platform, responses(StatusCode::OK))]
pub async fn handler() -> laravel::Result<Json<PlatformNavigation>> {
    // The platform's queues span every organization.
    let requests = Order::unscoped()
        .filter(Order::status.eq(OrderStatus::Requested))
        .count()
        .await?;
    let slips = Payment::unscoped()
        .filter(Payment::status.eq(PaymentStatus::InReview))
        .count()
        .await?;

    Ok(Json(PlatformNavigation {
        billing_waiting: requests + slips,
    }))
}
