use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::filed_in;
use crate::models::{Folder, FolderDocument, FolderShare, FolderVisibility, User};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct FoldersPageProps {
    pub title: String,
    pub folders: Vec<FolderListItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub visibility: FolderVisibility,
    pub owner_name: String,
    /// Whether the viewer owns it, and so may change it.
    pub owned: bool,
    pub document_count: u64,
    /// How many people and groups it's shared with; only sent to its owner.
    pub share_count: Option<u64>,
    pub updated_at: String,
}

/// The folders the user can see: their own first, then those shared with them, by name.
#[get(path = "/folders", group = Web, props = FoldersPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    let mut folders = Folder::scoped(tenant_id)
        .filter(Folder::visible_to(tenant_id, user.id))
        .with(Folder::created_by_user)
        .order_by(Folder::name.asc())
        .get()
        .await?;
    folders.sort_by_key(|folder| !folder.is_owned_by(user.id));
    let folder_ids: Vec<uuid::Uuid> = folders.iter().map(|folder| folder.id).collect();

    let filed = FolderDocument::scoped(tenant_id)
        .filter(filed_in(&folder_ids))
        .pluck(FolderDocument::folder_id)
        .await?;
    let shared = FolderShare::scoped(tenant_id)
        .filter(FolderShare::folder_id.is_in(&folder_ids) & FolderShare::live())
        .pluck(FolderShare::folder_id)
        .await?;
    let count = |ids: &[uuid::Uuid], id: uuid::Uuid| ids.iter().filter(|folder_id| **folder_id == id).count() as u64;

    let folders = folders
        .into_iter()
        .map(|folder| {
            let owned = folder.is_owned_by(user.id);

            FolderListItem {
                id: folder.id,
                visibility: folder.visibility,
                owner_name: folder.created_by_user.name.clone(),
                owned,
                document_count: count(&filed, folder.id),
                share_count: owned.then(|| count(&shared, folder.id)),
                updated_at: folder.updated_at.to_string(),
                name: folder.name,
            }
        })
        .collect();

    Ok(inertia::render(
        "Folders/Index",
        FoldersPageProps {
            title: "Folders".to_string(),
            folders,
        },
    ))
}
