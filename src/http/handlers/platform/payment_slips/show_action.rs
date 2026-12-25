use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::routing::Bound;
use laravel::storage::{self, FileResponse};
use route_macros::get;

use crate::models::{Document, Payment, User};

/// Downloads a payment's transfer slip, always as a file rather than shown in the browser. `404`
/// until it's arrived and passed the malware scan. Each download is logged.
#[get(path = "/platform/payments/{payment}/slip", group = Platform, responses(StatusCode::OK, StatusCode::NOT_FOUND))]
pub async fn handler(admin: Authenticated<User>, Bound(payment): Bound<Payment>) -> laravel::Result<FileResponse> {
    let document_id = payment
        .document_id
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let slip = Document::scoped(payment.tenant_id).find_or_fail(document_id).await?;
    if slip.deleted_at.is_some() || slip.upload_ended.is_none() || !slip.scan_status.is_usable() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    slip.ensure_stored_in_its_folder()?;

    tracing::info!(payment_id = %payment.id, admin_id = %admin.id, "Payment slip downloaded");

    Ok(storage::download(&slip.storage_key)?
        .name(slip.original_filename)
        .content_type(slip.content_type))
}
