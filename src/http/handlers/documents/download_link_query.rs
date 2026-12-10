use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::{http::Json, routing::Bound, storage, time::ToSpan};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;
use std::time::Duration;

use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::models::{Document, DocumentPolicy, User};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct DownloadLinkResponse {
    pub url: String,
}

#[get(
    path = "/documents/{document}/download-link",
    group = Web,
    responses(StatusCode::OK),
    middleware(EnsureTenantOwnership::<Document>::new()),
    middleware(
        LockModel::<Document>::new()
            .ttl(Duration::from_secs(600))
    )
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(document): Bound<Document>,
) -> laravel::Result<Json<DownloadLinkResponse>> {
    // let tenant_id = match current_tenant_id() {
    //     Some(id) => id,
    //     None => laravel::abort!(StatusCode::INTERNAL_SERVER_ERROR),
    // };
    // // Preserve tenant isolation. Now checked via middleware
    // if document.tenant_id != tenant_id {
    //     laravel::abort!(StatusCode::NOT_FOUND);
    // }

    document.ensure_is_document()?;

    user.authorize(DocumentPolicy::download, &document).await?;

    if document.upload_ended.is_none() {
        laravel::abort!(StatusCode::CONFLICT);
    }

    let url = storage::temporary_url(&document.storage_key, 5.minutes()).await?;

    Ok(Json(DownloadLinkResponse { url }))
}
