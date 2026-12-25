use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use crate::billing;
use crate::http::handlers::platform::plans::{invalid, parse_price};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Order, OrderStatus, User};

/// What a platform admin decided on a request.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct DecideOrderRequest {
    /// `active_unpaid` (approve, bill monthly), `waived` (approve, never billed),
    /// `awaiting_payment` (ask for payment now), `paid` (a payment made off the platform), or
    /// `declined`.
    #[validate(required)]
    pub status: OrderStatus,
    /// Required to decline.
    #[validate(max_length(1000))]
    pub reason: Option<String>,
    /// A different amount than worked out, as typed, such as `1250.50`.
    #[validate(max_length(30))]
    pub amount: Option<String>,
}

/// Decides a request: approving puts it into effect at once (a new term, an upgrade, a
/// scheduled downgrade, or packs), asking for payment holds it until it's paid. Refuses (`409`) a
/// request already decided, or an upgrade or downgrade whose term has since changed.
#[post(
    path = "/platform/orders/{order}/decision",
    group = Platform,
    body = DecideOrderRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut order): Bound<Order>,
    Valid(request): Valid<DecideOrderRequest>,
) -> laravel::Result<HttpResponse> {
    let reason = request
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|reason| !reason.is_empty());
    if request.status == OrderStatus::Declined && reason.is_none() {
        return Err(invalid("reason", "Say why it's declined; the organization sees it."));
    }
    if matches!(request.status, OrderStatus::Requested | OrderStatus::Cancelled) {
        return Err(invalid("status", "Choose a decision."));
    }
    let adjusted = match request
        .amount
        .as_deref()
        .map(str::trim)
        .filter(|amount| !amount.is_empty())
    {
        Some(amount) => Some(parse_price("amount", amount, order.currency)?),
        None => None,
    };

    billing::decide(&mut order, request.status, &user, reason.map(str::to_string), adjusted).await?;
    billing::notices::request_decided(&order).await;

    let message = match request.status {
        OrderStatus::ActiveUnpaid => "Approved. It's in effect, and goes on the next monthly bill.",
        OrderStatus::Waived => "Approved with the payment waived. It's in effect.",
        OrderStatus::Paid => "Marked paid. It's in effect.",
        OrderStatus::AwaitingPayment => "Payment was asked for. Nothing changes until it's paid.",
        _ => "Declined.",
    };

    Ok(inertia.flash("message", Message::info(message.to_string())).back())
}
