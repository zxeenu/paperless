use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::routing::Bound;
use laravel::storage::{self, FileResponse};
use route_macros::get;

use crate::models::{Document, Tenant, User};

/// An organization's logo, for the platform's Organizations page.
#[get(path = "/platform/tenants/{tenant}/logo", group = Platform, responses(StatusCode::OK, StatusCode::NOT_FOUND))]
pub async fn handler(_admin: Authenticated<User>, Bound(tenant): Bound<Tenant>) -> laravel::Result<FileResponse> {
    let document_id = tenant
        .logo_document_id
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let logo = Document::scoped(tenant.id).find_or_fail(document_id).await?;

    Ok(storage::response(&logo.storage_key)?.content_type(logo.content_type))
}
