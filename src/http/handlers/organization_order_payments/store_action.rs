use laravel::auth::{Authenticated, Authorizable};
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::rate_limit::Limit;
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use super::{SlipFor, StorePaymentRequest, check_slip, start_slip};
use crate::billing::CurrentPlan;
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{Order, OrderStatus, Payment, PaymentStatus, TenantPolicy, User};

/// Starts uploading the bank transfer slip for an order awaiting payment, straight to storage. It
/// goes to platform admins for review once it's arrived and been checked. Refuses (`409`) an order
/// not awaiting payment, or one with a slip already waiting. Needs `organization.manage`.
#[post(
    path = "/organization/orders/{order}/payments",
    group = Web,
    body = StorePaymentRequest,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Order>::new()),
    // Each call hands out a storage URL.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("payment-slips")),
)]
pub async fn handler(
    user: Authenticated<User>,
    plan: CurrentPlan,
    Bound(order): Bound<Order>,
    Valid(request): Valid<StorePaymentRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    user.authorize(TenantPolicy::manage, ()).await?;
    plan.ensure_billing()?;

    check_slip(&request)?;

    if order.status != OrderStatus::AwaitingPayment {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.noPaymentDue"));
    }
    let waiting = Payment::scoped(order.tenant_id)
        .filter(
            Payment::order_id.eq(Some(order.id))
                & Payment::status.is_in([PaymentStatus::Uploading, PaymentStatus::InReview]),
        )
        .exists()
        .await?;
    if waiting {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.slipAlreadyWaiting"));
    }

    start_slip(
        &user,
        order.tenant_id,
        SlipFor::Order(order.id),
        order.total(),
        &request,
    )
    .await
}
