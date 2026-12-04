use crate::models::Document;
use laravel::str;
use laravel::{
    http::Json,
    model::create,
    storage,
    time::{Timestamp, ToSpan},
    validation::Validate,
};
use route_macros::post;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema, TS)]
#[ts(export, rename = "UploadLinkRequest")]
pub struct UploadRequest {
    pub original_filename: String,
    pub content_type: String,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema, TS)]
#[ts(export, rename = "UploadLinkResponse")]
pub struct UploadResponse {
    pub key: String,
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: u64,
}

#[post(path = "/documents/upload/start", group = Web)]
pub async fn handler(request: laravel::http::Request) -> laravel::Result<Json<UploadResponse>> {
    let input = request.parse::<UploadRequest>()?;

    let id = str::uuid();
    let key = format!("documents/{id}");
    tracing::debug!(key);
    let expires_in = 300;

    let disk = storage::disk("s3")?;
    let upload = disk.temporary_upload_url(&key, 5.minutes()).await?;

    let document = create!(Document {
        storage_key: key.clone(),
        original_filename: input.original_filename,
        content_type: input.content_type.clone(),
        upload_started: Timestamp::now(),
        upload_ended: None,
    })
    .await?;

    let mut headers: BTreeMap<String, String> = upload
        .headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_string()))
        .collect();

    headers.insert("content-type".to_string(), input.content_type);

    Ok(Json(UploadResponse {
        key: document.storage_key,
        url: upload.url,
        method: upload.method.to_string(),
        headers,
        expires_in,
    }))
}
