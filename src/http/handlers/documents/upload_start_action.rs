use crate::models::{Document, DynamicPlatformConfig, User};
use crate::tenancy::current_tenant_id;
use crate::text;
use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::http::middleware::Throttle;
use laravel::rate_limit::Limit;
use laravel::str;
use laravel::{
    http::Json,
    model::create,
    storage,
    time::{Timestamp, ToSpan},
    validation::{InvalidInput, ValidRequest, Validate},
};
use route_macros::post;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct UploadRequest {
    #[validate(required, max_length(255))]
    pub original_filename: String,
    pub content_type: String,
    /// The file's size, checked against the platform's limit before storage accepts it. Storage
    /// can't enforce it, so the uploaded file is measured again once it arrives.
    pub size_bytes: i64,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct UploadResponse {
    pub key: String,
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: u64,
}

#[post(
    path = "/documents/upload/start",
    group = Web,
    body = UploadRequest,
    responses(StatusCode::CREATED, StatusCode::UNPROCESSABLE_ENTITY),
    // Each call hands out a storage URL, so a runaway script can't fill storage.
    middleware(Throttle::per_minute(20).and(Limit::per_hour(200)).bucket("document-uploads")),
)]
pub async fn handler(
    auth: Auth<User>,
    request: ValidRequest<UploadRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    let user = match auth.user().await? {
        Some(user) => user,
        None => {
            tracing::warn!("User should exist for this route!");
            laravel::abort!(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let mut errors = InvalidInput::new();
    let max_bytes = DynamicPlatformConfig::max_pdf_upload_bytes().await?;
    if request.content_type != "application/pdf" || !text::names_a_pdf(&request.original_filename) {
        errors.add("original_filename", "Only PDF files can be uploaded.");
    } else if request.size_bytes <= 0 {
        errors.add("size_bytes", "The file is empty.");
    } else if request.size_bytes > max_bytes {
        errors.add(
            "size_bytes",
            format!("PDFs can be at most {} MB.", max_bytes / 1024 / 1024),
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let id = str::uuid();
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let key = Document::storage_key_for(tenant_id, &id.to_string())?;
    tracing::debug!(key);

    let expires_in = 300;

    let upload = storage::temporary_upload_url(&key, 5.minutes()).await?;

    let document = create!(Document {
        created_by_user_id: Some(user.id),
        storage_key: key.clone(),
        original_filename: text::clean_pdf_filename(&request.original_filename),
        content_type: request.content_type.clone(),
        size_bytes: None::<i64>,
        sha256: None::<String>,
        upload_started: Timestamp::now(),
        upload_ended: None,
        deactivated_at: None,
        deactivated_by_user_id: None,
        deleted_at: None,
        deleted_by_user_id: None,
    })
    .await?;

    let mut headers: BTreeMap<String, String> = upload
        .headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_string()))
        .collect();

    headers.insert("content-type".to_string(), request.content_type.clone());

    // Created: the document's record exists, waiting for its file.
    Ok((
        StatusCode::CREATED,
        Json(UploadResponse {
            key: document.storage_key,
            url: upload.url,
            method: upload.method.to_string(),
            headers,
            expires_in,
        }),
    ))
}
