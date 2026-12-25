//! Paying for an order or an invoice: the organization uploads its bank transfer slip for review.

pub mod store_action;

use laravel::db::sqlx::types::uuid::Uuid;
use laravel::http::{Json, StatusCode};
use laravel::model::create;
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;

use crate::downloads::Links;
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::listeners::payments::{MAX_SLIP_BYTES, SLIP_TYPES};
use crate::models::{Document, DocumentKind, Payment, PaymentProvider, PaymentStatus, User};
use crate::money::Money;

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

/// What a slip pays.
#[derive(Clone, Copy, Debug)]
pub enum SlipFor {
    Order(Uuid),
    Invoice(Uuid),
}

/// Refuses (`422`) a slip that isn't a PDF, PNG or JPEG of at most 10 MB.
pub fn check_slip(request: &StorePaymentRequest) -> laravel::Result<()> {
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

    Ok(())
}

/// Records the slip's document and its payment of `amount` for `target`, and signs the link to
/// upload it straight to storage.
pub async fn start_slip(
    user: &User,
    tenant_id: Uuid,
    target: SlipFor,
    amount: Money,
    request: &StorePaymentRequest,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    let extension = match request.content_type.as_str() {
        "application/pdf" => "pdf",
        "image/png" => "png",
        _ => "jpg",
    };
    let key = Document::storage_key_for(tenant_id, &format!("payment-slips/{}.{extension}", str::uuid()))?;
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
        tenant_id: tenant_id,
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
    let (order_id, invoice_id) = match target {
        SlipFor::Order(id) => (Some(id), None),
        SlipFor::Invoice(id) => (None, Some(id)),
    };
    create!(Payment {
        tenant_id: tenant_id,
        order_id: order_id,
        invoice_id: invoice_id,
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
