use laravel::{http::Json, routing::Bound, storage, time::ToSpan};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;
use std::time::Duration;

use crate::http::middleware::LockModel;
use crate::models::Document;
use crate::tenancy::current_tenant_id;

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct DownloadLinkResponse {
    pub url: String,
}

#[get(
    path = "/documents/{document}/download-link",
    group = Web,
    responses(200),
    middleware(
        LockModel::<Document>::new()
            .ttl(Duration::from_secs(600))
    )
)]
pub async fn handler(Bound(document): Bound<Document>) -> laravel::Result<Json<DownloadLinkResponse>> {
    let tenant_id = match current_tenant_id() {
        Some(id) => id,
        None => laravel::abort!(500),
    };

    // Preserve tenant isolation.
    if document.tenant_id != tenant_id {
        laravel::abort!(404);
    }

    if document.upload_ended.is_none() {
        laravel::abort!(409);
    }

    let url = storage::temporary_url(&document.storage_key, 5.minutes()).await?;

    Ok(Json(DownloadLinkResponse { url }))
}
