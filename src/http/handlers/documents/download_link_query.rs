use laravel::auth::Authenticated;
use laravel::{http::Json, routing::Bound, storage, time::ToSpan};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;
use std::time::Duration;

use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::models::{Document, User};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct DownloadLinkResponse {
    pub url: String,
}

#[get(
    path = "/documents/{document}/download-link",
    group = Web,
    responses(200),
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
    //     None => laravel::abort!(500),
    // };
    // // Preserve tenant isolation. Now checked via middleware
    // if document.tenant_id != tenant_id {
    //     laravel::abort!(404);
    // }

    document.ensure_is_document()?;

    if !document.involves(user.id).await? {
        laravel::abort!(
            403,
            "Only the document's uploader and its workflows' creators and signatories can download it."
        );
    }

    if document.upload_ended.is_none() {
        laravel::abort!(409);
    }

    let url = storage::temporary_url(&document.storage_key, 5.minutes()).await?;

    Ok(Json(DownloadLinkResponse { url }))
}
