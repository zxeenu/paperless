use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use crate::billing;
use crate::http::handlers::platform::plans::invalid;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Invoice, InvoiceStatus, Order, OrderStatus, Payment, PaymentStatus, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct ReviewPaymentRequest {
    /// Whether the slip shows the money arrived.
    pub approved: bool,
    /// Required to reject; the organization sees it.
    #[validate(max_length(1000))]
    pub reason: Option<String>,
}

/// Reviews a transfer slip for a request or an invoice. Approving marks it paid (a request goes
/// into effect); rejecting, with a reason, leaves it due so the organization can send another.
/// Refuses (`409`) a slip already reviewed, or one for something no longer due.
#[post(
    path = "/platform/payments/{payment}/review",
    group = Platform,
    body = ReviewPaymentRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(payment): Bound<Payment>,
    Valid(request): Valid<ReviewPaymentRequest>,
) -> laravel::Result<HttpResponse> {
    let reason = request
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
        .map(str::to_string);
    if !request.approved && reason.is_none() {
        return Err(invalid("reason", "Say why it's rejected; the organization sees it."));
    }
    if payment.status != PaymentStatus::InReview {
        laravel::abort!(StatusCode::CONFLICT, "This slip has already been reviewed.");
    }
    let mut order = match payment.order_id {
        Some(id) => Some(Order::scoped(payment.tenant_id).find_or_fail(id).await?),
        None => None,
    };
    let invoice = match payment.invoice_id {
        Some(id) => Some(Invoice::scoped(payment.tenant_id).find_or_fail(id).await?),
        None => None,
    };
    let due = match (&order, &invoice) {
        (Some(order), _) => order.status == OrderStatus::AwaitingPayment,
        (_, Some(invoice)) => invoice.status == InvoiceStatus::Open,
        _ => false,
    };
    if !due {
        laravel::abort!(StatusCode::CONFLICT, "What it pays for is no longer due.");
    }

    let status = if request.approved {
        PaymentStatus::Approved
    } else {
        PaymentStatus::Rejected
    };
    db::transaction(async |_| {
        let reviewed = Payment::scoped(payment.tenant_id)
            .filter(Payment::id.eq(payment.id) & Payment::status.eq(PaymentStatus::InReview))
            .update()
            .status(status)
            .reason(reason.clone())
            .reviewed_by_user_id(Some(admin.id))
            .reviewed_at(Some(laravel::now().timestamp()))
            .await?;
        if reviewed == 0 {
            laravel::abort!(StatusCode::CONFLICT, "This slip has already been reviewed.");
        }
        if request.approved {
            if let Some(order) = order.as_mut() {
                // Boxed, as together these are too large for a thread's stack.
                Box::pin(billing::decide(order, OrderStatus::Paid, &admin, None, None)).await?;
            }
            if let Some(invoice) = &invoice {
                billing::invoices::settle(invoice, InvoiceStatus::Paid, &admin, None).await?;
            }
        }

        Ok(())
    })
    .await?;
    billing::notices::payment_reviewed(&payment, request.approved, reason.as_deref()).await;

    let message = if request.approved {
        "Payment approved. It's paid."
    } else {
        "Slip rejected. The organization can send another."
    };

    Ok(inertia.flash("message", Message::info(message.to_string())).back())
}
