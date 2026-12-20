use laravel::auth::Authenticated;
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::http::middleware::Throttle;
use laravel::model::create;
use laravel::rate_limit::Limit;
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, ValidRequest, Validate};
use route_macros::post;
use serde::Deserialize;

use crate::downloads::Links;
use crate::http::handlers::documents::upload_start_action::UploadResponse;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::listeners::signatures::MAX_SIGNATURE_BYTES;
use crate::models::{Document, DocumentKind, User};
use crate::tenancy::current_tenant_id;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct SignatureUploadRequest {
    /// The image's size, at most 1 MB. The upload link is signed for exactly this size, so
    /// storage refuses any other.
    pub size_bytes: i64,
}

/// Starts uploading a signature image straight to storage.
///
/// The file is checked once storage reports it uploaded, before it becomes the user's signature.
#[post(
    path = "/signatures/upload/start",
    group = Web,
    body = SignatureUploadRequest,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    // Each call hands out a storage URL, and people rarely change their signature.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("signature-uploads")),
)]
pub async fn handler(
    user: Authenticated<User>,
    request: ValidRequest<SignatureUploadRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    let mut errors = InvalidInput::new();
    if request.size_bytes <= 0 {
        errors.add("size_bytes", crate::tr!("signatures.theImageIsEmpty"));
    } else if request.size_bytes > MAX_SIGNATURE_BYTES {
        errors.add("size_bytes", crate::tr!("signatures.yourSignatureMustBe"));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let key = Document::storage_key_for(tenant_id, &format!("signatures/{}.png", str::uuid()))?;

    let upload = laravel::resolve::<Links>()
        .await?
        .upload(&key, "image/png", request.size_bytes)
        .await?;

    create!(Document {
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
