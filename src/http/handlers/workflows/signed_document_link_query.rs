use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::{http::Json, routing::Bound, storage, time::ToSpan};
use route_macros::get;

use crate::http::handlers::documents::download_link_query::DownloadLinkResponse;
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{Document, DocumentPolicy, DocumentWorkflow, User};

/// A short-lived link to the approved workflow's signed copy. Whoever may download the original
/// may download the copy; `404` until it has been made.
#[get(
    path = "/workflows/{document_workflow}/signed-document/download-link",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Json<DownloadLinkResponse>> {
    let original = Document::find_or_fail(workflow.original_document_id).await?;
    user.authorize(DocumentPolicy::download, &original).await?;

    let signed_document_id = workflow
        .signed_document_id
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let signed = Document::find_or_fail(signed_document_id).await?;

    let url = storage::temporary_url(&signed.storage_key, 5.minutes()).await?;

    Ok(Json(DownloadLinkResponse { url }))
}
