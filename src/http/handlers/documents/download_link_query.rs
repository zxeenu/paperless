use laravel::{db::sqlx::types::uuid, http::Json, routing::Params, storage, time::ToSpan};
use laravel_openapi::schemars;
use route_macros::get;
use serde::{Deserialize, Serialize};

use crate::models::Document;
use crate::tenancy::current_tenant_id;

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct DownloadLinkResponse {
    pub url: String,
}

#[derive(Deserialize)]
pub struct DownloadLinkParams {
    pub document: String,
}

#[get(path = "/documents/{document}/download-link", group = Web, responses(200))]
pub async fn handler(Params(document_id): Params<uuid::Uuid>) -> laravel::Result<Json<DownloadLinkResponse>> {
    let tenant_id = match current_tenant_id() {
        Some(id) => id,
        None => laravel::abort!(500),
    };

    let document = match Document::query()
        .filter(Document::id.eq(document_id) & Document::tenant_id.eq(tenant_id))
        .first()
        .await?
    {
        Some(document) => document,
        None => laravel::abort!(404),
    };

    if document.upload_ended.is_none() {
        laravel::abort!(409);
    }

    let url = storage::temporary_url(&document.storage_key, 5.minutes()).await?;

    Ok(Json(DownloadLinkResponse { url }))
}
