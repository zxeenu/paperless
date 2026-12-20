use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{Document, Folder, FolderDocument, FolderPolicy, User};

/// Takes a document out of a folder; the document itself stays. Its owner may, and whoever added
/// it while they may still add documents.
#[delete(
    path = "/folders/{folder}/documents/{document}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Folder>::new()),
    middleware(EnsureTenantOwnership::<Document>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(folder): Bound<Folder>,
    Bound(document): Bound<Document>,
) -> laravel::Result<HttpResponse> {
    folder.ensure_exists()?;

    let filing = FolderDocument::scoped(folder.tenant_id)
        .filter(
            FolderDocument::folder_id.eq(folder.id)
                & FolderDocument::document_id.eq(document.id)
                & FolderDocument::deleted_at.is_null(),
        )
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    user.authorize(FolderPolicy::take_out, &filing).await?;

    let taken_out = db::transaction(async |_| folder.take_out(&document, user.id).await).await?;
    if !taken_out {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!(
                "folders.wasTakenOutOf",
                filename = document.original_filename,
                folder = folder.name
            )),
        )
        .back())
}
