use laravel::http::StatusCode;
use laravel::storage::{self, FileResponse};
use route_macros::get;

use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{Document, Tenant};
use crate::tenancy::current_tenant_id;

/// The organization's logo. Anyone may load it, since the login page shows it before sign-in.
#[get(
    path = "/organization/logo",
    group = Web,
    responses(StatusCode::OK, StatusCode::NOT_FOUND),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler() -> laravel::Result<FileResponse> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let document_id = tenant
        .logo_document_id
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let logo = Document::scoped(tenant.id).find_or_fail(document_id).await?;

    Ok(storage::response(&logo.storage_key)?.content_type(logo.content_type))
}
