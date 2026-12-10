use laravel::auth::{Authenticated, Authorizable};
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::rate_limit::Limit;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::{StoreLogoRequest, start_upload};
use crate::http::handlers::documents::upload_start_action::UploadResponse;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{Tenant, TenantPolicy, User};
use crate::tenancy::current_tenant_id;

/// Starts uploading a new logo for the organization, straight to storage. It replaces the old one
/// once storage has it and it's been checked.
#[post(
    path = "/organization/logo",
    group = Web,
    body = StoreLogoRequest,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    // Each call hands out a storage URL, and logos rarely change.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("logo-uploads")),
)]
pub async fn handler(
    user: Authenticated<User>,
    request: ValidRequest<StoreLogoRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;

    start_upload(&tenant, &request, &user).await
}
