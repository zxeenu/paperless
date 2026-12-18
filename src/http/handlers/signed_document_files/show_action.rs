use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Response;
use laravel::http::{Query, Request, StatusCode};
use laravel::routing::Bound;
use route_macros::get;

use crate::downloads;
use crate::http::handlers::document_files::{FileQuery, fetches_from_the_start};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{Document, DocumentDownload, DocumentPolicy, DocumentWorkflow, DownloadAction, User};

/// The approved workflow's signed copy, shown in the browser or, with `download`, saved under its
/// name. Whoever may download the original may get the copy; `404` until it has been made. Each
/// request is checked and logged.
#[get(
    path = "/workflows/{document_workflow}/signed-document/file",
    group = Web,
    query = FileQuery,
    responses(StatusCode::OK, StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
    Query(query): Query<FileQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let original = Document::scoped(workflow.tenant_id)
        .find_or_fail(workflow.original_document_id)
        .await?;
    user.authorize(DocumentPolicy::download, &original).await?;

    let signed_document_id = workflow
        .signed_document_id
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let signed = Document::scoped(workflow.tenant_id)
        .find_or_fail(signed_document_id)
        .await?;

    if fetches_from_the_start(&request) {
        let action = DownloadAction::from(query.download);
        DocumentDownload::record(&user, &signed, &original, Some(workflow.id), action).await?;
    }

    downloads::serve(&signed, query.download).await
}
