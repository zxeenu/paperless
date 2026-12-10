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

/// Files a document in some of the user's own folders, skipping ones it's in already. Taking it
/// out is done from the folder.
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

    let fileable = Document::query()
        .filter(Folder::fileable_by(&user, document.tenant_id).await? & Document::id.eq(document.id))
        .exists()
        .await?;
    if !fileable {
        laravel::abort!(StatusCode::FORBIDDEN, "You can only file your own documents.");
    }

    let folders = Folder::query()
        .filter(
            Folder::tenant_id.eq(document.tenant_id)
                & Folder::id.is_in(&request.folder_ids)
                & Folder::created_by_user_id.eq(user.id)
                & Folder::deleted_at.is_null(),
        )
        .get()
        .await?;
    if folders.len() != request.folder_ids.len() {
        let mut errors = InvalidInput::new();
        errors.add("folder_ids", "You can only file documents in your own folders.");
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
        [folder] => format!("{} was filed in {}.", document.original_filename, folder.name),
        _ => format!("{} was filed in {} folders.", document.original_filename, folders.len()),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
