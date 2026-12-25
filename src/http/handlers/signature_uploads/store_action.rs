use laravel::auth::Authenticated;
use laravel::http::middleware::Throttle;
use laravel::http::{Json, Request, StatusCode};
use laravel::model::create;
use laravel::rate_limit::Limit;
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest};
use route_macros::post;

use crate::billing::CurrentPlan;
use crate::downloads::Links;
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::listeners::signatures::MAX_SIGNATURE_BYTES;
use crate::models::{Document, DocumentKind, User};
use crate::tenancy::CurrentTenant;

#[laravel::input]
#[derive(laravel_openapi::schemars::JsonSchema)]
pub struct SignatureUploadRequest {
    /// The image's size, at most 1 MB. The upload link is signed for exactly this size, so
    /// storage refuses any other.
    pub size_bytes: i64,
}

impl ValidatesRequest for SignatureUploadRequest {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field(
            "size_bytes",
            [
                Rule::min_value(1).message(crate::tr!("signatures.theImageIsEmpty")),
                Rule::max_value(MAX_SIGNATURE_BYTES).message(crate::tr!("signatures.yourSignatureMustBe")),
            ],
        ))
    }
}

/// Starts uploading a signature image straight to storage.
///
/// The file is checked once storage reports it uploaded, before it becomes the user's signature.
#[post(
    path = "/signatures/uploads",
    group = Web,
    body = SignatureUploadRequest,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    // Each call hands out a storage URL, and people rarely change their signature.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("signature-uploads")),
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    plan: CurrentPlan,
    request: ValidRequest<SignatureUploadRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    plan.ensure_room(request.size_bytes).await?;
    let key = Document::storage_key_for(tenant.id, &format!("signatures/{}.png", str::uuid()))?;

    let upload = laravel::resolve::<Links>()
        .await?
        .upload(&key, "image/png", request.size_bytes)
        .await?;

    create!(Document {
        tenant_id: tenant.id,
        kind: DocumentKind::Signature,
        created_by_user_id: Some(user.id),
        storage_key: key.clone(),
        original_filename: "signature.png",
        content_type: "image/png",
        size_bytes: Some(request.size_bytes),
        sha256: None::<String>,
        upload_started: Timestamp::now(),
        upload_ended: None,
    })
    .await?;

    // Created: the signature's document record exists, waiting for its image.
    Ok((StatusCode::CREATED, Json(UploadResponse::new(key, upload))))
}
