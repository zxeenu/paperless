use laravel::http::Json;
use laravel::http::middleware::Throttle;
use laravel::routing::Params;
use route_macros::get;
use serde::Serialize;

use super::{SignedCopyMatch, normalized, signed_copy};
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

#[derive(Serialize, schemars::JsonSchema)]
pub struct PublicVerificationResponse {
    /// Set when the file is a signed copy Paperless issued.
    pub signed_copy: Option<SignedCopyMatch>,
}

/// Whether a SHA-256 is a signed copy's, for anyone: only that, and when it was approved.
#[get(
    path = "/verify/{sha256}",
    group = Web,
    responses(StatusCode::OK, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(Throttle::per_minute(20).bucket("verifications")),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(Params(sha256): Params<String>) -> laravel::Result<Json<PublicVerificationResponse>> {
    Ok(Json(PublicVerificationResponse {
        signed_copy: signed_copy(&normalized(&sha256)?).await?,
    }))
}
