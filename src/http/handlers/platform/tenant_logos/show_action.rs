use laravel::auth::Authenticated;
use laravel::routing::Bound;
use laravel::storage::FileResponse;
use route_macros::get;

use crate::http::handlers::organization_logo::logo_response;
use crate::models::{Tenant, User};

/// An organization's logo, for the platform's Organizations page.
#[get(path = "/platform/tenants/{tenant}/logo", group = Platform, responses(StatusCode::OK, StatusCode::NOT_FOUND))]
pub async fn handler(_admin: Authenticated<User>, Bound(tenant): Bound<Tenant>) -> laravel::Result<FileResponse> {
    logo_response(&tenant).await
}
