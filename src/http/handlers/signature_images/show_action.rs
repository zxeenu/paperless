use laravel::auth::{Authenticated, Authorizable};
use laravel::http::{IntoResponse, Request, Response, StatusCode};
use laravel::routing::Bound;
use laravel::storage;
use route_macros::get;

use crate::http::handlers::document_files::fetches_from_the_start;
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    Document, DocumentDownload, DownloadAction, User, UserSignatureDocument, UserSignatureDocumentPolicy,
};

/// A saved signature's image, served through the app so it goes out as a PNG with our headers and
/// is checked and logged on every request. Only its owner may load it; `404` once it's been
/// replaced.
#[get(
    path = "/signatures/{user_signature_document}/image",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<UserSignatureDocument>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(signature): Bound<UserSignatureDocument>,
    request: Request,
) -> laravel::Result<Response> {
    if signature.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    user.authorize(UserSignatureDocumentPolicy::view, &signature).await?;

    let image = Document::scoped(signature.tenant_id)
        .find_or_fail(signature.document_id)
        .await?;
    if fetches_from_the_start(&request) {
        DocumentDownload::record(&user, &image, &image, None, DownloadAction::Opened).await?;
    }

    Ok(storage::response(&image.storage_key)?
        .content_type("image/png")
        .into_response()
        .with_header("cache-control", "private, no-store"))
}
