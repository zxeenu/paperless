use laravel::auth::{Authenticated, Authorizable};
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::rate_limit::Limit;
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use crate::billing::CurrentPlan;
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::http::handlers::organization_order_payments::{SlipFor, StorePaymentRequest, check_slip, start_slip};
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{Invoice, InvoiceStatus, Payment, PaymentStatus, TenantPolicy, User};

/// Starts uploading the bank transfer slip for an open invoice, straight to storage, as for a
/// request. Refuses (`409`) an invoice that isn't open, or one with a slip already waiting. Needs
/// `organization.manage`.
#[post(
    path = "/organization/invoices/{invoice}/payments",
    group = Web,
    body = StorePaymentRequest,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Invoice>::new()),
    // Each call hands out a storage URL.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("payment-slips")),
)]
pub async fn handler(
    user: Authenticated<User>,
    plan: CurrentPlan,
    Bound(invoice): Bound<Invoice>,
    Valid(request): Valid<StorePaymentRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    user.authorize(TenantPolicy::manage, ()).await?;
    plan.ensure_billing()?;
    check_slip(&request)?;

    if invoice.status != InvoiceStatus::Open {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.noPaymentDue"));
    }
    let waiting = Payment::scoped(invoice.tenant_id)
        .filter(
            Payment::invoice_id.eq(Some(invoice.id))
                & Payment::status.is_in([PaymentStatus::Uploading, PaymentStatus::InReview]),
        )
        .exists()
        .await?;
    if waiting {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.slipAlreadyWaiting"));
    }

    start_slip(
        &user,
        invoice.tenant_id,
        SlipFor::Invoice(invoice.id),
        invoice.total(),
        &request,
    )
    .await
}
