use laravel::storage::FileResponse;
use route_macros::get;

use super::logo_response;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::tenancy::CurrentTenant;

/// The organization's logo. Anyone may load it, since the login page shows it before sign-in.
#[get(
    path = "/organization/logo",
    group = Web,
    responses(StatusCode::OK, StatusCode::NOT_FOUND),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(CurrentTenant(tenant): CurrentTenant) -> laravel::Result<FileResponse> {
    logo_response(&tenant).await
}
