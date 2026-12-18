pub mod destroy_action;
pub mod folder_page;
pub mod folders_page;
pub mod store_action;
pub mod update_action;

use laravel::db::Condition;
use laravel::db::sqlx::types::uuid;

use crate::models::{Document, DocumentKind, FolderDocument};

/// A folder's name, as the folder form sends it.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct SaveFolderRequest {
    #[validate(required, max_length(100))]
    pub name: String,
}

/// Matches the documents filed in the folders that are still there to see: filed and not taken
/// out, finished uploading, and not deleted.
pub(crate) fn filed_in(folder_ids: &[uuid::Uuid]) -> Condition {
    // Only narrows filings that callers have already scoped to their folders.
    let documents = Document::unscoped()
        .filter(
            Document::kind.eq(DocumentKind::Document)
                & Document::upload_ended.is_not_null()
                & Document::deleted_at.is_null(),
        )
        .select_column(Document::id);

    FolderDocument::folder_id.is_in(folder_ids)
        & FolderDocument::deleted_at.is_null()
        & FolderDocument::document_id.is_in(documents)
}
