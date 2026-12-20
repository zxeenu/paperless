use laravel::auth::Authenticated;
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{Document, Folder, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct FileInFoldersRequest {
    #[validate(required, distinct)]
    pub folder_ids: Vec<uuid::Uuid>,
}

/// Files a document in some of the folders the user may add to, skipping ones it's in already.
/// Taking it out is done from the folder.
#[post(
    path = "/documents/{document}/folders",
    group = Web,
    body = FileInFoldersRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Document>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(document): Bound<Document>,
    request: ValidRequest<FileInFoldersRequest>,
) -> laravel::Result<HttpResponse> {
    document.ensure_is_document()?;

    let fileable = Document::scoped(document.tenant_id)
        .filter(Folder::fileable_by(&user, document.tenant_id).await? & Document::id.eq(document.id))
        .exists()
        .await?;
    if !fileable {
        laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("folders.youCanOnlyFile"));
    }

    let folders = Folder::scoped(document.tenant_id)
        .filter(Folder::id.is_in(&request.folder_ids) & Folder::addable_by(document.tenant_id, user.id))
        .get()
        .await?;
    if folders.len() != request.folder_ids.len() {
        let mut errors = InvalidInput::new();
        errors.add("folder_ids", crate::tr!("folders.youCanOnlyFileDocuments"));
        return Err(errors.into());
    }

    db::transaction(async |_| {
        for folder in &folders {
            folder.file(&[document.id], user.id).await?;
        }

        Ok(())
    })
    .await?;

    let message = match folders.as_slice() {
        [folder] => crate::tr!(
            "folders.documentFiledIn",
            filename = document.original_filename,
            folder = folder.name
        ),
        _ => crate::tr!(
            "folders.documentFiledInFolders",
            filename = document.original_filename,
            count = folders.len()
        ),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
