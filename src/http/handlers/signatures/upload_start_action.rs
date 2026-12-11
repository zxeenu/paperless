use laravel::auth::Authenticated;
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::http::middleware::Throttle;
use laravel::model::create;
use laravel::rate_limit::Limit;
use laravel::storage;
use laravel::str;
use laravel::time::{Timestamp, ToSpan};
use route_macros::post;
use std::collections::BTreeMap;

use crate::http::handlers::documents::upload_start_action::UploadResponse;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::{Document, DocumentKind, User};
use crate::tenancy::current_tenant_id;

const UPLOAD_EXPIRES_IN_SECONDS: u64 = 300;

/// Starts uploading a signature image straight to storage.
///
/// The file is checked once storage reports it uploaded, before it becomes the user's signature.
#[post(
    path = "/signatures/upload/start",
    group = Web,
    responses(StatusCode::CREATED, StatusCode::FORBIDDEN),
    middleware(forbid_impersonation),
    // Each call hands out a storage URL, and people rarely change their signature.
    middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("signature-uploads")),
)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let key = Document::storage_key_for(tenant_id, &format!("signatures/{}.png", str::uuid()))?;

    let upload = storage::temporary_upload_url(&key, 5.minutes()).await?;

    create!(Document {
        kind: DocumentKind::Signature,
        created_by_user_id: Some(user.id),
        storage_key: key.clone(),
        original_filename: "signature.png",
        content_type: "image/png",
        size_bytes: None::<i64>,
        sha256: None::<String>,
        upload_started: Timestamp::now(),
        upload_ended: None,
    })
    .await?;

    let mut headers: BTreeMap<String, String> = upload
        .headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_string()))
        .collect();

    headers.insert("content-type".to_string(), "image/png".to_string());

    // Created: the signature's document record exists, waiting for its image.
    Ok((
        StatusCode::CREATED,
        Json(UploadResponse {
            key,
            url: upload.url,
            method: upload.method.to_string(),
            headers,
            expires_in: UPLOAD_EXPIRES_IN_SECONDS,
        }),
    ))
}
