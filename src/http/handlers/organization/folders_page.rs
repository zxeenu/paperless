use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::Owner;
use crate::http::handlers::folders::filed_in;
use crate::models::{Folder, FolderDocument, FolderPolicy, FolderVisibility, User};
use crate::tenancy::CurrentTenant;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationFoldersQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Matches the folder's name.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
    /// Only folders whose owner is no longer a member.
    #[default]
    pub orphaned: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationFoldersPageProps {
    pub title: String,
    pub folders: Vec<OrganizationFolderItem>,
    /// The organization's members, to give a folder to.
    pub members: Vec<Owner>,
    pub filters: OrganizationFoldersQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationFolderItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub owner: Owner,
    /// Whether its owner is still a member; if not, nobody can manage it until it's given to
    /// someone.
    pub owner_is_member: bool,
    pub visibility: FolderVisibility,
    pub show_workflows: bool,
    pub document_count: u64,
    pub created_at: String,
}

/// Every folder in the organization, by name, with its owner, so those allowed to reassign
/// folders (`folders.reassign`) can give one a new owner, such as when its owner leaves.
#[get(
    path = "/organization/folders",
    group = Web,
    props = OrganizationFoldersPageProps,
    query = OrganizationFoldersQuery,
    responses(StatusCode::FORBIDDEN)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Query(filters): Query<OrganizationFoldersQuery>,
) -> laravel::Result<Page> {
    user.authorize(FolderPolicy::reassign, ()).await?;

    let search = filters.search.trim();
    let members = User::members_of(tenant.id).await?;
    let member_ids: Vec<uuid::Uuid> = members.iter().map(|member| member.id).collect();

    let paginator = Folder::scoped(tenant.id)
        .filter(Folder::deleted_at.is_null())
        .filter((!search.is_empty()).then(|| Folder::name.contains(search)))
        .filter(filters.orphaned.then(|| Folder::owner_user_id.is_not_in(&member_ids)))
        .with(Folder::owner)
        .order_by(Folder::name.asc())
        .order_by(Folder::id.asc())
        .paginate(25)
        .await?;
    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let total = paginator.total();

    let folders = paginator.into_items();
    let folder_ids: Vec<uuid::Uuid> = folders.iter().map(|folder| folder.id).collect();
    let filed = FolderDocument::scoped(tenant.id)
        .filter(filed_in(&folder_ids))
        .pluck(FolderDocument::folder_id)
        .await?;

    let folders = folders
        .into_iter()
        .map(|folder| OrganizationFolderItem {
            id: folder.id,
            name: folder.name.clone(),
            owner: Owner::from(&*folder.owner),
            owner_is_member: member_ids.contains(&folder.owner_user_id),
            visibility: folder.visibility,
            show_workflows: folder.show_workflows,
            document_count: filed.iter().filter(|folder_id| **folder_id == folder.id).count() as u64,
            created_at: folder.created_at.to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Organization/Folders",
        OrganizationFoldersPageProps {
            title: "Organization folders".to_string(),
            folders,
            members: members.iter().map(Owner::from).collect(),
            filters,
            current_page,
            last_page,
            total,
        },
    ))
}
