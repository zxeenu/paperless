pub mod destroy_action;
pub mod show_action;
pub mod store_action;

use std::collections::BTreeMap;

use laravel::http::{Json, StatusCode};
use laravel::storage;
use laravel::time::ToSpan;
use laravel::validation::{InvalidInput, Validate};
use serde::Deserialize;

use crate::http::handlers::documents::upload_start_action::UploadResponse;
use crate::listeners::logos::{LOGO_TYPES, MAX_LOGO_BYTES};
use crate::models::{Tenant, User};

/// The logo about to be uploaded straight to storage. The file is checked again once it's there:
/// it must really be an image of this type.
#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct StoreLogoRequest {
    /// `image/png`, `image/jpeg`, `image/gif`, `image/webp` or `image/bmp`. Not SVG, which can
    /// carry scripts.
    #[validate(required, max_length(50))]
    pub content_type: String,
    pub size_bytes: i64,
}

/// Records a pending logo for `tenant` and hands out where to upload it.
pub async fn start_upload(
    tenant: &Tenant,
    request: &StoreLogoRequest,
    by: &User,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    let mut errors = InvalidInput::new();
    if !LOGO_TYPES.contains(&request.content_type.as_str()) {
        errors.add("content_type", "Logos must be PNG, JPEG, GIF, WebP or BMP images.");
    } else if request.size_bytes <= 0 {
        errors.add("size_bytes", "The image is empty.");
    } else if request.size_bytes > MAX_LOGO_BYTES {
        errors.add("size_bytes", "Logos can be at most 1 MB.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let logo = tenant.start_logo(&request.content_type, by).await?;
    let upload = storage::temporary_upload_url(&logo.storage_key, 5.minutes()).await?;

    let mut headers: BTreeMap<String, String> = upload
        .headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_string()))
        .collect();
    // Storage keeps the type the upload declares, and the check compares the file with it.
    headers.insert("content-type".to_string(), request.content_type.clone());

    // Created: the logo's document record exists, waiting for its image.
    Ok((
        StatusCode::CREATED,
        Json(UploadResponse {
            key: logo.storage_key,
            url: upload.url,
            method: upload.method.to_string(),
            headers,
            expires_in: 300,
        }),
    ))
}
