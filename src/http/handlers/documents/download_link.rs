use laravel::{http::Json, storage, time::ToSpan};
use route_macros::get;
use serde::Serialize;
use ts_rs::TS;

use crate::models::Document;

#[derive(Serialize, TS)]
#[ts(export, rename = "DownloadLinkResponse")]
pub struct DownloadLinkResponse {
    pub url: String,
}

#[get(path = "/documents/{document}/download-link", group = Web)]
pub async fn handler(document: Document) -> laravel::Result<Json<DownloadLinkResponse>> {
    // Only allow downloads after the upload has completed.
    if document.upload_ended.is_none() {
        laravel::abort!(409);
    }

    let disk = storage::disk("s3")?;

    let url = disk.temporary_url(&document.storage_key, 5.minutes()).await?;

    Ok(Json(DownloadLinkResponse { url }))
}
