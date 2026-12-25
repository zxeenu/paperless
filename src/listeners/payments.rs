use laravel::db::sqlx::types::uuid;
use laravel::event::{Event, listener};
use laravel::storage;

use crate::events::payments::{PaymentSlipProcessed, PaymentSlipUploaded};
use crate::models::{Document, DocumentKind, Payment, PaymentStatus};
use crate::uploads;

pub const MAX_SLIP_BYTES: i64 = 10 * 1024 * 1024;

/// What a slip may be, by content type: a PDF or a photo of the receipt.
pub const SLIP_TYPES: [&str; 3] = ["application/pdf", "image/png", "image/jpeg"];

/// Sends an uploaded slip for review once it's shown to be the PDF or image it was declared as.
///
/// The browser uploads straight to storage, so this is the first time the app sees the file.
#[listener(queued, tries = 3)]
pub async fn review_uploaded_slip(event: Event<PaymentSlipUploaded>) -> laravel::Result<()> {
    // The event carries only the document's id; its file is checked to be in its organization's folder.
    let Some(document) = Document::unscoped().find(event.document_id).await? else {
        return Ok(());
    };
    if document.kind != DocumentKind::PaymentSlip || document.deleted_at.is_some() {
        return Ok(());
    }
    let Some(payment) = waiting_payment(&document).await? else {
        return Ok(());
    };

    document.ensure_stored_in_its_folder()?;
    let bytes = storage::get(&document.storage_key).await?;
    let actual = if bytes.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else {
        uploads::image_type(&bytes)
    };
    if actual != Some(document.content_type.as_str()) {
        document.versioned_update().deleted_at(Some(laravel::now())).await?;
        return slip_refused(document.id, crate::tr!("billing.slipMustBe")).await;
    }

    Payment::scoped(payment.tenant_id)
        .filter(Payment::id.eq(payment.id) & Payment::status.eq(PaymentStatus::Uploading))
        .update()
        .status(PaymentStatus::InReview)
        .await?;
    crate::billing::notices::slip_waiting(&payment).await;

    if let Some(user_id) = payment.submitted_by_user_id {
        PaymentSlipProcessed {
            user_id,
            saved: true,
            reason: None,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// Turns away the payment whose slip `document_id` couldn't be used, telling whoever sent it why.
pub async fn slip_refused(document_id: uuid::Uuid, reason: String) -> laravel::Result<()> {
    // Storage's events start from the document alone.
    let Some(payment) = Payment::unscoped()
        .filter(Payment::document_id.eq(document_id) & Payment::status.eq(PaymentStatus::Uploading))
        .first()
        .await?
    else {
        return Ok(());
    };

    Payment::scoped(payment.tenant_id)
        .filter(Payment::id.eq(payment.id))
        .update()
        .status(PaymentStatus::Rejected)
        .reason(Some(reason.clone()))
        .reviewed_at(Some(laravel::now().timestamp()))
        .await?;

    if let Some(user_id) = payment.submitted_by_user_id {
        PaymentSlipProcessed {
            user_id,
            saved: false,
            reason: Some(reason),
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

async fn waiting_payment(document: &Document) -> laravel::Result<Option<Payment>> {
    Payment::scoped(document.tenant_id)
        .filter(Payment::document_id.eq(document.id) & Payment::status.eq(PaymentStatus::Uploading))
        .first()
        .await
}
