use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Response;
use laravel::http::{Query, Request, StatusCode};
use laravel::routing::Bound;
use route_macros::get;

use super::{FileQuery, fetches_from_the_start};
use crate::downloads;
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{Document, DocumentDownload, DocumentPolicy, DownloadAction, User};

/// The document's PDF, shown in the browser or, with `download`, saved under its name: streamed,
/// or for a large file a redirect to a one-minute storage link. For anyone who may download it,
/// checked on every request; each one is logged.
#[get(
    path = "/documents/{document}/file",
    group = Web,
    query = FileQuery,
    responses(StatusCode::OK, StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(EnsureTenantOwnership::<Document>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(document): Bound<Document>,
    Query(query): Query<FileQuery>,
    request: Request,
) -> laravel::Result<Response> {
    document.ensure_is_document()?;
    user.authorize(DocumentPolicy::download, &document).await?;
    if document.upload_ended.is_none() {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("documents.theDocumentIsntAvailable"));
    }

    if fetches_from_the_start(&request) {
        DocumentDownload::record(&user, &document, &document, None, DownloadAction::from(query.download)).await?;
    }

    downloads::serve(&document, query.download).await
}
