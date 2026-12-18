use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::filed_in;
use crate::http::handlers::groups::{MemberOption, member_options};
use crate::http::handlers::workflows::workflows_page::{WorkflowListItem, list_item, with_list_details};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    Document, DocumentWorkflow, Folder, FolderDocument, FolderPolicy, FolderShare, FolderVisibility, Group, User,
    WorkflowStatus,
};

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderPageProps {
    pub title: String,
    pub folder: FolderSummary,
    pub documents: Vec<FolderDocumentItem>,
    /// The started workflows on its documents, newest first, when the folder shows them; empty
    /// otherwise.
    pub workflows: Vec<WorkflowListItem>,
    pub can: FolderAbilities,
    /// Who the folder is shared with, for everyone who can see it.
    pub shared_with: SharedWith,
    /// Who the folder is shared with and what it can be shared with; only for its owner.
    pub sharing: Option<FolderSharing>,
    /// The documents the viewer can add to it; empty for those who may not add.
    pub addable_documents: Vec<DocumentOption>,
}

/// What the viewer may do with the folder, from `FolderPolicy`.
#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderAbilities {
    /// Add their documents: `FolderPolicy::add_documents`.
    pub add_documents: bool,
    /// See its history: `FolderPolicy::view_history`.
    pub view_history: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderSummary {
    pub id: uuid::Uuid,
    pub name: String,
    pub visibility: FolderVisibility,
    /// Whether everyone who can see it may also see the approvals of workflows on its documents.
    pub show_workflows: bool,
    pub owner_name: String,
    /// Whether the viewer owns it, and so may change it.
    pub owned: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderDocumentItem {
    /// The document's id.
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub uploader_name: Option<String>,
    pub filed_at: String,
    /// Whether the viewer may take it out: `FolderPolicy::take_out`.
    pub removable: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentOption {
    pub id: uuid::Uuid,
    pub original_filename: String,
}

/// The people and groups a folder is shared with directly, by name, alphabetically. A folder
/// shared with the whole organization says so in its `visibility` instead.
#[derive(Serialize, schemars::JsonSchema)]
pub struct SharedWith {
    pub people: Vec<String>,
    pub groups: Vec<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderSharing {
    pub user_ids: Vec<uuid::Uuid>,
    pub group_ids: Vec<uuid::Uuid>,
    /// Of `user_ids`, those who may add their own documents.
    pub adding_user_ids: Vec<uuid::Uuid>,
    /// Of `group_ids`, those whose members may add their own documents.
    pub adding_group_ids: Vec<uuid::Uuid>,
    /// The organization's other members, to share with.
    pub members: Vec<MemberOption>,
    /// The groups the owner may share with, and those it's shared with already.
    pub groups: Vec<GroupOption>,
    pub can_share_with_organization: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct GroupOption {
    pub id: uuid::Uuid,
    pub name: String,
    /// Whether the owner may share with it now. A group it's shared with already stays shared
    /// even when they no longer may, until they take it off.
    pub shareable: bool,
}

/// A folder and its documents, for anyone who can see it, with the workflows on them when the
/// folder shows them. Those who may add get the documents they can add; its owner also gets what
/// they need to share it.
#[get(
    path = "/folders/{folder}",
    group = Web,
    props = FolderPageProps,
    responses(StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(user: Authenticated<User>, Bound(folder): Bound<Folder>) -> laravel::Result<Page> {
    folder.ensure_exists()?;
    user.authorize(FolderPolicy::view, &folder).await?;

    let owned = folder.is_owned_by(user.id);
    let owner = User::find_or_fail(folder.owner_user_id).await?;

    let filings = FolderDocument::scoped(folder.tenant_id)
        .filter(filed_in(&[folder.id]))
        .with(FolderDocument::document)
        .order_by(FolderDocument::created_at.desc())
        .get()
        .await?;
    let uploader_ids: Vec<uuid::Uuid> = filings
        .iter()
        .filter_map(|filing| filing.document.created_by_user_id)
        .collect();
    let uploaders = User::query().filter(User::id.is_in(&uploader_ids)).get().await?;

    let can = FolderAbilities {
        add_documents: user.can(FolderPolicy::add_documents, &folder).await?,
        view_history: user.can(FolderPolicy::view_history, &folder).await?,
    };

    let documents = filings
        .iter()
        .map(|filing| FolderDocumentItem {
            id: filing.document_id,
            original_filename: filing.document.original_filename.clone(),
            uploader_name: uploaders
                .iter()
                .find(|uploader| Some(uploader.id) == filing.document.created_by_user_id)
                .map(|uploader| uploader.name.clone()),
            filed_at: filing.created_at.to_string(),
            // As `FolderPolicy::take_out` decides, without loading the folder again for each.
            removable: owned || (can.add_documents && filing.added_by_user_id == Some(user.id)),
        })
        .collect();

    let filed: Vec<uuid::Uuid> = filings.iter().map(|filing| filing.document_id).collect();
    let workflows = if folder.show_workflows {
        workflows(&user, &folder, &filed).await?
    } else {
        Vec::new()
    };
    let addable_documents = if can.add_documents {
        addable_documents(&user, &folder, &filed).await?
    } else {
        Vec::new()
    };
    let sharing = if owned {
        Some(sharing(&user, &folder).await?)
    } else {
        None
    };

    let shared_with = shared_with(&folder).await?;

    Ok(inertia::render(
        "Folders/Show",
        FolderPageProps {
            title: folder.name.clone(),
            folder: FolderSummary {
                id: folder.id,
                name: folder.name,
                visibility: folder.visibility,
                show_workflows: folder.show_workflows,
                owner_name: owner.name,
                owned,
            },
            documents,
            workflows,
            can,
            shared_with,
            sharing,
            addable_documents,
        },
    ))
}

async fn shared_with(folder: &Folder) -> laravel::Result<SharedWith> {
    let shares = FolderShare::scoped(folder.tenant_id)
        .filter(FolderShare::folder_id.eq(folder.id) & FolderShare::live())
        .get()
        .await?;
    let user_ids: Vec<uuid::Uuid> = shares.iter().filter_map(|share| share.user_id).collect();
    let group_ids: Vec<uuid::Uuid> = shares.iter().filter_map(|share| share.group_id).collect();

    Ok(SharedWith {
        people: User::query()
            .filter(User::id.is_in(&user_ids))
            .order_by(User::name.asc())
            .pluck(User::name)
            .await?,
        groups: Group::scoped(folder.tenant_id)
            .filter(Group::id.is_in(&group_ids))
            .order_by(Group::name.asc())
            .pluck(Group::name)
            .await?,
    })
}

async fn sharing(user: &User, folder: &Folder) -> laravel::Result<FolderSharing> {
    let shares = FolderShare::scoped(folder.tenant_id)
        .filter(FolderShare::folder_id.eq(folder.id) & FolderShare::live())
        .get()
        .await?;
    let group_ids: Vec<uuid::Uuid> = shares.iter().filter_map(|share| share.group_id).collect();

    let shareable = Group::shareable_by(user, folder.tenant_id).await?;
    let mut groups: Vec<GroupOption> = Group::scoped(folder.tenant_id)
        .filter(Group::id.is_in(&group_ids))
        .get()
        .await?
        .into_iter()
        .chain(shareable.iter().filter(|group| !group_ids.contains(&group.id)).cloned())
        .map(|group| GroupOption {
            shareable: shareable.iter().any(|option| option.id == group.id),
            id: group.id,
            name: group.name,
        })
        .collect();
    groups.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(FolderSharing {
        user_ids: shares.iter().filter_map(|share| share.user_id).collect(),
        adding_user_ids: shares
            .iter()
            .filter(|share| share.can_add_documents)
            .filter_map(|share| share.user_id)
            .collect(),
        adding_group_ids: shares
            .iter()
            .filter(|share| share.can_add_documents)
            .filter_map(|share| share.group_id)
            .collect(),
        group_ids,
        members: member_options(folder.tenant_id)
            .await?
            .into_iter()
            .filter(|member| member.id != user.id)
            .collect(),
        groups,
        can_share_with_organization: user.can(FolderPolicy::share_with_organization, ()).await?,
    })
}

/// The started workflows on the folder's documents, newest first. Drafts stay their creator's.
async fn workflows(user: &User, folder: &Folder, filed: &[uuid::Uuid]) -> laravel::Result<Vec<WorkflowListItem>> {
    let started = DocumentWorkflow::scoped(folder.tenant_id).filter(
        DocumentWorkflow::original_document_id.is_in(filed)
            & DocumentWorkflow::status.ne(WorkflowStatus::Draft)
            & DocumentWorkflow::deleted_at.is_null(),
    );

    let mut items = Vec::new();
    for workflow in with_list_details(started)
        .order_by(DocumentWorkflow::created_at.desc())
        .order_by(DocumentWorkflow::id.desc())
        .get()
        .await?
    {
        items.push(list_item(user, &workflow).await?);
    }

    Ok(items)
}

/// The documents the viewer may add to the folder that aren't in it yet: their own uploads, or
/// every document for those who may see every document.
async fn addable_documents(user: &User, folder: &Folder, filed: &[uuid::Uuid]) -> laravel::Result<Vec<DocumentOption>> {
    let documents = Document::scoped(folder.tenant_id)
        .filter(Folder::fileable_by(user, folder.tenant_id).await? & Document::id.is_not_in(filed));

    Ok(documents
        .order_by(Document::original_filename.asc())
        .get()
        .await?
        .into_iter()
        .map(|document| DocumentOption {
            id: document.id,
            original_filename: document.original_filename,
        })
        .collect())
}
