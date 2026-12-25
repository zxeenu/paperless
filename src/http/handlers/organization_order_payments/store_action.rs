use laravel::auth::{Authenticated, Authorizable};
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::model::create;
use laravel::rate_limit::Limit;
use laravel::routing::Bound;
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, Valid};
use route_macros::post;

use crate::billing::CurrentPlan;
use crate::downloads::Links;
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::listeners::payments::{MAX_SLIP_BYTES, SLIP_TYPES};
use crate::models::{
    Document, DocumentKind, Order, OrderStatus, Payment, PaymentProvider, PaymentStatus, TenantPolicy, User,
};

/// The transfer slip about to be uploaded straight to storage. It's checked again once it's there.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StorePaymentRequest {
    /// `application/pdf`, `image/png` or `image/jpeg`.
    #[validate(required, max_length(50))]
    pub content_type: String,
    #[validate(required)]
    pub size_bytes: i64,
    /// The slip's file name, as the organization had it.
    #[validate(max_length(255))]
    pub filename: Option<String>,
    /// The transfer's reference, if the bank gave one.
    #[validate(max_length(255))]
    pub reference: Option<String>,
}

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

    let mut errors = InvalidInput::new();
    if !SLIP_TYPES.contains(&request.content_type.as_str()) {
        errors.add("content_type", crate::tr!("billing.slipMustBe"));
    }
    if !(1..=MAX_SLIP_BYTES).contains(&request.size_bytes) {
        errors.add("size_bytes", crate::tr!("billing.slipMustBe"));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    if order.status != OrderStatus::AwaitingPayment {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.noPaymentDue"));
    }
    let waiting = Payment::scoped(order.tenant_id)
        .filter(
            Payment::order_id.eq(order.id) & Payment::status.is_in([PaymentStatus::Uploading, PaymentStatus::InReview]),
        )
        .exists()
        .await?;
    if waiting {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.slipAlreadyWaiting"));
    }

    let extension = match request.content_type.as_str() {
        "application/pdf" => "pdf",
        "image/png" => "png",
        _ => "jpg",
    };
    let key = Document::storage_key_for(order.tenant_id, &format!("payment-slips/{}.{extension}", str::uuid()))?;
    let upload = laravel::resolve::<Links>()
        .await?
        .upload(&key, &request.content_type, request.size_bytes)
        .await?;

    let filename = request
        .filename
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| format!("slip.{extension}"), crate::text::clean_line);
    let document = create!(Document {
        tenant_id: order.tenant_id,
        kind: DocumentKind::PaymentSlip,
        created_by_user_id: Some(user.id),
        storage_key: key.clone(),
        original_filename: filename,
        content_type: request.content_type.clone(),
        size_bytes: Some(request.size_bytes),
        sha256: None::<String>,
        upload_started: Timestamp::now(),
        upload_ended: None,
    })
    .await?;
    let amount = order.amount();
    create!(Payment {
        tenant_id: order.tenant_id,
        order_id: order.id,
        provider: PaymentProvider::BankSlip,
        status: PaymentStatus::Uploading,
        amount_minor: amount.minor,
        currency: amount.currency,
        document_id: Some(document.id),
        reference: request
            .reference
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string),
        submitted_by_user_id: Some(user.id),
        reviewed_by_user_id: None::<laravel::db::sqlx::types::uuid::Uuid>,
        reviewed_at: None::<Timestamp>,
        reason: None::<String>,
    })
    .await?;

    // Created: the payment exists, waiting for its slip.
    Ok((StatusCode::CREATED, Json(UploadResponse::new(key, upload))))
}
