use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{Document, Folder, FolderPolicy, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct FileDocumentsRequest {
    #[validate(required, distinct)]
    pub document_ids: Vec<uuid::Uuid>,
}

/// Files documents in a folder, skipping ones already there. Its owner may, and those it's
/// shared with who may add, only with their own uploads unless they may see every document.
#[post(
    path = "/folders/{folder}/documents",
    group = Web,
    body = FileDocumentsRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(folder): Bound<Folder>,
    request: ValidRequest<FileDocumentsRequest>,
) -> laravel::Result<HttpResponse> {
    folder.ensure_exists()?;
    user.authorize(FolderPolicy::add_documents, &folder).await?;

    let document_ids = Document::scoped(folder.tenant_id)
        .filter(Folder::fileable_by(&user, folder.tenant_id).await? & Document::id.is_in(&request.document_ids))
        .pluck(Document::id)
        .await?;

    if document_ids.len() != request.document_ids.len() {
        let mut errors = InvalidInput::new();
        errors.add("document_ids", crate::tr!("folders.youCanOnlyFile"));
        return Err(errors.into());
    }

    db::transaction(async |_| folder.file(&document_ids, user.id).await).await?;

    let message = match document_ids.len() {
        1 => crate::tr!("folders.oneDocumentFiled", folder = folder.name),
        count => crate::tr!("folders.documentsFiled", count = count, folder = folder.name),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
