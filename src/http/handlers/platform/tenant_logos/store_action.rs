use laravel::auth::Authenticated;
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::rate_limit::Limit;
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::http::handlers::organization_logo::{StoreLogoRequest, start_upload};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{Tenant, User};

/// Starts uploading a new logo for an organization, straight to storage. It replaces the old one
/// once storage has it and it's been checked.
#[post(
    path = "/platform/tenants/{tenant}/logo",
    group = Platform,
    body = StoreLogoRequest,
    responses(StatusCode::CREATED, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    // Each call hands out a storage URL, and logos rarely change.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("logo-uploads")),
)]
pub async fn handler(
    admin: Authenticated<User>,
    Bound(tenant): Bound<Tenant>,
    request: ValidRequest<StoreLogoRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    start_upload(&tenant, &request, &admin).await
}
