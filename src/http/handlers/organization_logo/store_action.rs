use laravel::auth::{Authenticated, Authorizable};
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::rate_limit::Limit;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::{StoreLogoRequest, start_upload};
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{TenantPolicy, User};
use crate::tenancy::CurrentTenant;

/// Starts uploading a new logo for the organization, straight to storage. It replaces the old one
/// once storage has it and it's been checked.
#[post(
    path = "/organization/logo",
    group = Web,
    body = StoreLogoRequest,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    // Each call hands out a storage URL, and logos rarely change.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("logo-uploads")),
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    request: ValidRequest<StoreLogoRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    user.authorize(TenantPolicy::manage, ()).await?;

    start_upload(&tenant, &request, &user).await
}
