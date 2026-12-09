use laravel::Enum;
use laravel::auth::{Access, Authorizable, policy};
use laravel::db::Condition;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::permission::allow_with;
use crate::models::{Document, DocumentKind, DocumentPolicy, Group, PermissionName, Tenant, User};

/// Who sees a folder besides its owner and the people and groups it's shared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderVisibility {
    Private,
    /// Everyone in the organization.
    Organization,
}

/// A set of documents its owner shares. A document can be in many folders, and anyone who can
/// see a folder can see and download its documents.
#[tenant_owned]
#[model]
pub struct Folder {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub created_by_user_id: uuid::Uuid,

    pub name: String,
    #[default]
    pub visibility: FolderVisibility,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub created_by_user: BelongsTo<User>,
    #[has_many]
    pub documents: HasMany<FolderDocument>,
    #[has_many]
    pub shares: HasMany<FolderShare>,
}

impl Folder {
    pub fn is_owned_by(&self, user_id: uuid::Uuid) -> bool {
        self.created_by_user_id == user_id
    }

    /// Deleted folders are treated as if they didn't exist.
    pub fn ensure_exists(&self) -> laravel::Result<()> {
        laravel::abort_if(self.deleted_at.is_some(), 404)
    }

    pub async fn soft_delete(&mut self, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        self.update()
            .deleted_at(Some(laravel::now().timestamp()))
            .deleted_by_user_id(Some(by_user_id))
            .await?;

        Ok(())
    }

    /// Matches the tenant's folders the user can see: their own, the organization's, and those
    /// shared with them or with a group they're in. Deleted folders and groups count for nothing.
    pub fn visible_to(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> Condition {
        let groups = Group::query()
            .filter(Group::with_member(tenant_id, user_id))
            .select_column(Group::id);
        let shared = FolderShare::query()
            .filter(
                FolderShare::tenant_id.eq(tenant_id)
                    & (FolderShare::user_id.eq(user_id) | FolderShare::group_id.is_in(groups)),
            )
            .select_column(FolderShare::folder_id);

        Folder::tenant_id.eq(tenant_id)
            & Folder::deleted_at.is_null()
            & (Folder::created_by_user_id.eq(user_id)
                | Folder::visibility.eq(FolderVisibility::Organization)
                | Folder::id.is_in(shared))
    }

    pub async fn is_visible_to(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Folder::query()
            .filter(Folder::id.eq(self.id) & Folder::visible_to(self.tenant_id, user_id))
            .exists()
            .await
    }

    /// Whether the document is in a folder the user can see.
    pub async fn shares_document_with(document: &Document, user_id: uuid::Uuid) -> laravel::Result<bool> {
        let folders = FolderDocument::query()
            .filter(FolderDocument::document_id.eq(document.id) & FolderDocument::deleted_at.is_null())
            .select_column(FolderDocument::folder_id);

        Folder::query()
            .filter(Folder::id.is_in(folders) & Folder::visible_to(document.tenant_id, user_id))
            .exists()
            .await
    }

    /// Matches the documents in the tenant the user may file in their folders: their own
    /// uploads, or every document for those who may see every document. Only finished, live
    /// documents can be filed.
    pub async fn fileable_by(user: &User, tenant_id: uuid::Uuid) -> laravel::Result<Condition> {
        let documents = Document::tenant_id.eq(tenant_id)
            & Document::kind.eq(DocumentKind::Document)
            & Document::upload_ended.is_not_null()
            & Document::deleted_at.is_null();

        Ok(if user.can(DocumentPolicy::view_any, ()).await? {
            documents
        } else {
            documents & Document::created_by_user_id.eq(user.id)
        })
    }

    /// Files the documents in the folder, by `by_user_id`, skipping ones already in it.
    pub async fn file(&self, document_ids: &[uuid::Uuid], by_user_id: uuid::Uuid) -> laravel::Result<()> {
        let filed = FolderDocument::query()
            .filter(FolderDocument::folder_id.eq(self.id) & FolderDocument::deleted_at.is_null())
            .pluck(FolderDocument::document_id)
            .await?;

        for &document_id in document_ids.iter().filter(|id| !filed.contains(id)) {
            create!(FolderDocument {
                tenant_id: self.tenant_id,
                folder_id: self.id,
                document_id: document_id,
                added_by_user_id: Some(by_user_id),
            })
            .await?;
        }

        Ok(())
    }

    /// Makes the folder shared with exactly `user_ids` and `group_ids`, by `by_user_id`.
    pub async fn sync_shares(
        &self,
        user_ids: &[uuid::Uuid],
        group_ids: &[uuid::Uuid],
        by_user_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        let current = FolderShare::query()
            .filter(FolderShare::folder_id.eq(self.id))
            .get()
            .await?;

        for share in &current {
            let wanted = match (share.user_id, share.group_id) {
                (Some(user_id), _) => user_ids.contains(&user_id),
                (_, Some(group_id)) => group_ids.contains(&group_id),
                _ => false,
            };
            if !wanted {
                share.clone().delete().await?;
            }
        }

        for &user_id in user_ids {
            if !current.iter().any(|share| share.user_id == Some(user_id)) {
                create!(FolderShare {
                    tenant_id: self.tenant_id,
                    folder_id: self.id,
                    user_id: Some(user_id),
                    group_id: None::<uuid::Uuid>,
                    shared_by_user_id: Some(by_user_id),
                })
                .await?;
            }
        }
        for &group_id in group_ids {
            if !current.iter().any(|share| share.group_id == Some(group_id)) {
                create!(FolderShare {
                    tenant_id: self.tenant_id,
                    folder_id: self.id,
                    user_id: None::<uuid::Uuid>,
                    group_id: Some(group_id),
                    shared_by_user_id: Some(by_user_id),
                })
                .await?;
            }
        }

        Ok(())
    }
}

/// Files a document in a folder. Taking it out soft-deletes the row; filing it again adds a new one.
#[tenant_owned]
#[model]
pub struct FolderDocument {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub folder_id: uuid::Uuid,
    pub document_id: uuid::Uuid,
    pub added_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub folder: BelongsTo<Folder>,
    #[belongs_to]
    pub document: BelongsTo<Document>,
}

/// Shares a folder with one member or one group.
#[tenant_owned]
#[model]
pub struct FolderShare {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub folder_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub group_id: Option<uuid::Uuid>,
    pub shared_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub folder: BelongsTo<Folder>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub group: BelongsTo<Option<Group>>,
}

impl FolderShare {
    /// Matches shares that still count: with a person, or with a group that hasn't been deleted.
    pub fn live() -> Condition {
        let groups = Group::query()
            .filter(Group::deleted_at.is_null())
            .select_column(Group::id);

        FolderShare::user_id.is_not_null() | FolderShare::group_id.is_in(groups)
    }
}

/// Anyone may make private folders. Only the owner changes a folder, its documents and who it's
/// shared with; showing it to the whole organization or to groups needs a permission.
pub struct FolderPolicy;

#[policy]
impl FolderPolicy {
    pub async fn view(user: &User, folder: &Folder) -> laravel::Result<Access> {
        Ok(if folder.is_visible_to(user.id).await? {
            Access::allow()
        } else {
            Access::deny("This folder isn't shared with you.")
        })
    }

    /// Renaming, deleting, filing documents in it and sharing it.
    pub fn manage(user: &User, folder: &Folder) -> Access {
        if folder.is_owned_by(user.id) {
            Access::allow()
        } else {
            Access::deny("Only the folder's owner can change it.")
        }
    }

    pub async fn share_with_organization(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ShareFoldersWithOrganization,
            "You aren't allowed to share folders with the whole organization.",
        )
        .await
    }

    pub async fn share_with_groups(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ShareFoldersWithGroups,
            "You aren't allowed to share folders with groups.",
        )
        .await
    }
}

#[factory(Folder)]
pub struct FolderFactory;

impl FolderFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Folder> {
        create!(Folder {
            tenant: Tenant::factory(),
            created_by_user: User::factory(),
            name: "Contracts",
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |folder, _| folder.tenant_id(tenant_id))
    }

    pub fn owned_by(self, user_id: uuid::Uuid) -> Self {
        self.state(move |folder, _| folder.created_by_user_id(user_id))
    }

    pub fn for_organization(self) -> Self {
        self.state(|folder, _| folder.visibility(FolderVisibility::Organization))
    }
}
