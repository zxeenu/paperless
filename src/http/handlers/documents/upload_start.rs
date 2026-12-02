use std::collections::BTreeMap;

use laravel::{http::Json, storage, time::ToSpan, validation::Validate};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Deserialize, Validate, TS)]
#[ts(export, rename = "UploadLinkRequest")]
pub struct UploadRequest {
    pub content_type: String,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "UploadLinkResponse")]
pub struct UploadResponse {
    pub key: String,
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: u64,
}

pub async fn handler(request: laravel::http::Request) -> laravel::Result<Json<UploadResponse>> {
    let input = request.parse::<UploadRequest>()?;

    let key = format!("documents/{}", Uuid::new_v4());
    let expires_in = 300;

    let disk = storage::disk("s3")?;

    let upload = disk.temporary_upload_url(&key, 5.minutes()).await?;

    let mut headers: BTreeMap<String, String> = upload
        .headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_string()))
        .collect();

    headers.insert("content-type".to_string(), input.content_type);

    Ok(Json(UploadResponse {
        key,
        url: upload.url,
        method: upload.method.to_string(),
        headers,
        expires_in,
    }))
}
