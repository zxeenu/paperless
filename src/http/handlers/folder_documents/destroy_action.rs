use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{Document, Folder, FolderDocument, FolderPolicy, User};

/// Takes a document out of a folder; the document itself stays. Only the folder's owner may.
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
    user.authorize(FolderPolicy::manage, &folder).await?;

    let taken_out = FolderDocument::scoped(folder.tenant_id)
        .filter(
            FolderDocument::folder_id.eq(folder.id)
                & FolderDocument::document_id.eq(document.id)
                & FolderDocument::deleted_at.is_null(),
        )
        .update()
        .deleted_at(Some(laravel::now().timestamp()))
        .deleted_by_user_id(Some(user.id))
        .await?;

    if taken_out == 0 {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} was taken out of {}.",
                document.original_filename, folder.name
            )),
        )
        .back())
}
