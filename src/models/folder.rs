use laravel::Enum;
use laravel::auth::{Access, Authorizable, policy};
use laravel::db::Condition;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use crate::http::handlers::folders::folder_page;
use crate::models::permission::allow_with;
use crate::models::user_log::change;
use crate::models::{
    Document, DocumentKind, DocumentPolicy, FolderLog, Group, NotificationType, PermissionName, Tenant, User,
};
use crate::notifications::{Notification, notify};

/// Who sees a folder besides its owner and the people and groups it's shared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderVisibility {
    Private,
    /// Everyone in the organization.
    Organization,
}

/// A set of documents its owner shares. A document can be in many folders, and anyone who can
/// see a folder can see and download its documents; the owner chooses who else may add to it, and
/// whether everyone who sees it may also see the approvals of workflows on its documents.
#[tenant_owned]
#[model]
pub struct Folder {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub owner_user_id: uuid::Uuid,

    pub name: String,
    #[default]
    pub visibility: FolderVisibility,
    #[default]
    pub show_workflows: bool,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to(foreign_key = "owner_user_id")]
    pub owner: BelongsTo<User>,
    #[has_many]
    pub documents: HasMany<FolderDocument>,
    #[has_many]
    pub shares: HasMany<FolderShare>,
}

/// Who a folder is shared with, and which of them may add documents to it. Those who may add
/// are among those it's shared with.
#[derive(Clone, Debug, Default)]
pub struct Shares {
    pub user_ids: Vec<uuid::Uuid>,
    pub group_ids: Vec<uuid::Uuid>,
    pub adding_user_ids: Vec<uuid::Uuid>,
    pub adding_group_ids: Vec<uuid::Uuid>,
}

/// How a folder is shared, by name, to record what a change to it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharingSnapshot {
    visibility: FolderVisibility,
    show_workflows: bool,
    /// Each person or group it's shared with, by name, and whether they may add documents.
    shares: BTreeMap<String, bool>,
}

impl SharingSnapshot {
    /// What changed from `self` to `after`, for the folder's log; `None` when nothing did.
    pub fn changes(&self, after: &SharingSnapshot) -> Option<serde_json::Value> {
        let mut changes = serde_json::Map::new();
        if let Some(change) = change(&self.visibility, &after.visibility) {
            changes.insert("visibility".into(), change);
        }
        if let Some(change) = change(&self.show_workflows, &after.show_workflows) {
            changes.insert("show_workflows".into(), change);
        }

        let before = &self.shares;
        let named = |matches: &dyn Fn(&String, bool) -> bool, shares: &BTreeMap<String, bool>| {
            shares
                .iter()
                .filter(|(name, can_add)| matches(name, **can_add))
                .map(|(name, _)| serde_json::Value::from(name.as_str()))
                .collect::<Vec<_>>()
        };
        for (key, list) in [
            ("shared", named(&|name, _| !before.contains_key(name), &after.shares)),
            ("unshared", named(&|name, _| !after.shares.contains_key(name), before)),
            (
                "may_add",
                named(
                    &|name, can_add| can_add && before.get(name) != Some(&true),
                    &after.shares,
                ),
            ),
            (
                "may_not_add",
                named(
                    &|name, can_add| !can_add && before.get(name) == Some(&true),
                    &after.shares,
                ),
            ),
        ] {
            if !list.is_empty() {
                changes.insert(key.into(), list.into());
            }
        }

        (!changes.is_empty()).then(|| changes.into())
    }
}

impl Folder {
    pub fn is_owned_by(&self, user_id: uuid::Uuid) -> bool {
        self.owner_user_id == user_id
    }

    /// Deleted folders are treated as if they didn't exist.
    pub fn ensure_exists(&self) -> laravel::Result<()> {
        laravel::abort_if(self.deleted_at.is_some(), StatusCode::NOT_FOUND)
    }

    pub async fn soft_delete(&mut self, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        self.update()
            .deleted_at(Some(laravel::now().timestamp()))
            .deleted_by_user_id(Some(by_user_id))
            .await?;

        FolderLog::record(self, by_user_id, "folder.deleted", None).await
    }

    /// Matches the tenant's folders the user can see: their own, the organization's, and those
    /// shared with them or with a group they're in. Deleted folders and groups count for nothing.
    pub fn visible_to(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> Condition {
        let shared = FolderShare::scoped(tenant_id)
            .filter(FolderShare::with(tenant_id, user_id))
            .select_column(FolderShare::folder_id);

        Folder::tenant_id.eq(tenant_id)
            & Folder::deleted_at.is_null()
            & (Folder::owner_user_id.eq(user_id)
                | Folder::visibility.eq(FolderVisibility::Organization)
                | Folder::id.is_in(shared))
    }

    /// Matches the tenant's folders the user may add documents to: their own, and those shared
    /// with them, or with a group they're in, with leave to add.
    pub fn addable_by(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> Condition {
        let adding = FolderShare::scoped(tenant_id)
            .filter(FolderShare::with(tenant_id, user_id) & FolderShare::can_add_documents.eq(true))
            .select_column(FolderShare::folder_id);

        Folder::tenant_id.eq(tenant_id)
            & Folder::deleted_at.is_null()
            & (Folder::owner_user_id.eq(user_id) | Folder::id.is_in(adding))
    }

    pub async fn is_visible_to(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Folder::scoped(self.tenant_id)
            .filter(Folder::id.eq(self.id) & Folder::visible_to(self.tenant_id, user_id))
            .exists()
            .await
    }

    pub async fn accepts_documents_from(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Folder::scoped(self.tenant_id)
            .filter(Folder::id.eq(self.id) & Folder::addable_by(self.tenant_id, user_id))
            .exists()
            .await
    }

    /// Whether the document is in a folder the user can see.
    pub async fn shares_document_with(document: &Document, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Folder::scoped(document.tenant_id)
            .filter(Folder::id.is_in(holding(document)) & Folder::visible_to(document.tenant_id, user_id))
            .exists()
            .await
    }

    /// Whether the document is in a folder the user can see that shows its documents' workflows.
    pub async fn shows_workflows_of(document: &Document, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Folder::scoped(document.tenant_id)
            .filter(
                Folder::id.is_in(holding(document))
                    & Folder::show_workflows.eq(true)
                    & Folder::visible_to(document.tenant_id, user_id),
            )
            .exists()
            .await
    }

    /// How the folder is shared now, by name, to compare with after a change.
    pub async fn sharing_snapshot(&self) -> laravel::Result<SharingSnapshot> {
        let shares = FolderShare::scoped(self.tenant_id)
            .filter(FolderShare::folder_id.eq(self.id) & FolderShare::live())
            .get()
            .await?;
        let user_ids: Vec<uuid::Uuid> = shares.iter().filter_map(|share| share.user_id).collect();
        let group_ids: Vec<uuid::Uuid> = shares.iter().filter_map(|share| share.group_id).collect();
        let people = User::query().filter(User::id.is_in(&user_ids)).get().await?;
        let groups = Group::scoped(self.tenant_id)
            .filter(Group::id.is_in(&group_ids))
            .get()
            .await?;

        let name = |share: &FolderShare| match (share.user_id, share.group_id) {
            (Some(user_id), _) => people
                .iter()
                .find(|person| person.id == user_id)
                .map(|person| format!("{} ({})", person.name, person.email)),
            (_, Some(group_id)) => groups
                .iter()
                .find(|group| group.id == group_id)
                .map(|group| format!("the {} group", group.name)),
            _ => None,
        };

        Ok(SharingSnapshot {
            visibility: self.visibility,
            show_workflows: self.show_workflows,
            shares: shares
                .iter()
                .filter_map(|share| Some((name(share)?, share.can_add_documents)))
                .collect(),
        })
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

    /// Files the documents in the folder, by `by_user_id`, skipping ones already in it, and
    /// records each in the folder's log.
    pub async fn file(&self, document_ids: &[uuid::Uuid], by_user_id: uuid::Uuid) -> laravel::Result<()> {
        let filed = FolderDocument::scoped(self.tenant_id)
            .filter(FolderDocument::folder_id.eq(self.id) & FolderDocument::deleted_at.is_null())
            .pluck(FolderDocument::document_id)
            .await?;
        let new_ids: Vec<uuid::Uuid> = document_ids.iter().filter(|id| !filed.contains(id)).copied().collect();
        let documents = Document::scoped(self.tenant_id)
            .filter(Document::id.is_in(&new_ids))
            .get()
            .await?;

        for document in &documents {
            create!(FolderDocument {
                tenant_id: self.tenant_id,
                folder_id: self.id,
                document_id: document.id,
                added_by_user_id: Some(by_user_id),
            })
            .await?;
            FolderLog::record(self, by_user_id, "document.added", Some(document_entry(document))).await?;
        }

        Ok(())
    }

    /// Takes the document out of the folder, by `by_user_id`, and records it in the folder's log.
    /// Returns whether it was in the folder.
    pub async fn take_out(&self, document: &Document, by_user_id: uuid::Uuid) -> laravel::Result<bool> {
        let taken_out = FolderDocument::scoped(self.tenant_id)
            .filter(
                FolderDocument::folder_id.eq(self.id)
                    & FolderDocument::document_id.eq(document.id)
                    & FolderDocument::deleted_at.is_null(),
            )
            .update()
            .deleted_at(Some(laravel::now().timestamp()))
            .deleted_by_user_id(Some(by_user_id))
            .await?;
        if taken_out == 0 {
            return Ok(false);
        }

        FolderLog::record(self, by_user_id, "document.removed", Some(document_entry(document))).await?;
        Ok(true)
    }

    /// Makes the folder shared with exactly the people and groups in `shares`, letting exactly
    /// those it names add documents, by `by_user_id`.
    pub async fn sync_shares(&self, shares: &Shares, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        let current = FolderShare::scoped(self.tenant_id)
            .filter(FolderShare::folder_id.eq(self.id))
            .get()
            .await?;

        for share in &current {
            let (wanted, can_add) = match (share.user_id, share.group_id) {
                (Some(user_id), _) => (
                    shares.user_ids.contains(&user_id),
                    shares.adding_user_ids.contains(&user_id),
                ),
                (_, Some(group_id)) => (
                    shares.group_ids.contains(&group_id),
                    shares.adding_group_ids.contains(&group_id),
                ),
                _ => (false, false),
            };
            if !wanted {
                share.clone().delete().await?;
            } else if share.can_add_documents != can_add {
                share.clone().update().can_add_documents(can_add).await?;
            }
        }

        for &user_id in &shares.user_ids {
            if !current.iter().any(|share| share.user_id == Some(user_id)) {
                create!(FolderShare {
                    tenant_id: self.tenant_id,
                    folder_id: self.id,
                    user_id: Some(user_id),
                    group_id: None::<uuid::Uuid>,
                    shared_by_user_id: Some(by_user_id),
                    can_add_documents: shares.adding_user_ids.contains(&user_id),
                })
                .await?;
            }
        }
        for &group_id in &shares.group_ids {
            if !current.iter().any(|share| share.group_id == Some(group_id)) {
                create!(FolderShare {
                    tenant_id: self.tenant_id,
                    folder_id: self.id,
                    user_id: None::<uuid::Uuid>,
                    group_id: Some(group_id),
                    shared_by_user_id: Some(by_user_id),
                    can_add_documents: shares.adding_group_ids.contains(&group_id),
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Gives the folder to `new_owner_id`, by `by_user_id`. The previous owner keeps nothing of
    /// it but what they see through other shares; a share with the new owner is dropped, since
    /// owning it covers that.
    pub async fn change_owner(&mut self, new_owner_id: uuid::Uuid, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        let previous_owner_id = self.owner_user_id;
        let people: Vec<User> = User::query()
            .filter(User::id.is_in([previous_owner_id, new_owner_id, by_user_id]))
            .get()
            .await?;
        let person = |id: uuid::Uuid| people.iter().find(|user| user.id == id);
        let named = |id: uuid::Uuid| person(id).map(|user| user.name.clone()).unwrap_or_default();
        let described = |id: uuid::Uuid| {
            person(id)
                .map(|user| format!("{} ({})", user.name, user.email))
                .unwrap_or_default()
        };
        let entry = serde_json::json!({
            "owner": { "from": described(previous_owner_id), "to": described(new_owner_id) },
        });

        FolderShare::scoped(self.tenant_id)
            .filter(FolderShare::folder_id.eq(self.id) & FolderShare::user_id.eq(new_owner_id))
            .delete()
            .await?;
        self.update().owner_user_id(new_owner_id).await?;
        FolderLog::record(self, by_user_id, "owner.changed", Some(entry)).await?;

        notify(
            self.tenant_id,
            &[new_owner_id],
            Notification {
                r#type: NotificationType::FolderOwnerChanged,
                title: format!("{} is now yours", self.name),
                body: format!(
                    "{} gave you the {} folder, which {} owned. You can now rename, share and delete it.",
                    named(by_user_id),
                    self.name,
                    named(previous_owner_id)
                ),
                path: Some(folder_page::path(self)),
            },
        )
        .await?;
        notify(
            self.tenant_id,
            &[previous_owner_id],
            Notification {
                r#type: NotificationType::FolderOwnerChanged,
                title: format!("{} was given to {}", self.name, named(new_owner_id)),
                body: format!(
                    "{} gave the {} folder to {}. You no longer own it, and see it only if it's shared with you.",
                    named(by_user_id),
                    self.name,
                    named(new_owner_id)
                ),
                path: None,
            },
        )
        .await
    }
}

/// Which document a log entry is about, by name as it was then.
fn document_entry(document: &Document) -> serde_json::Value {
    serde_json::json!({ "document": document.original_filename, "document_id": document.id })
}

/// Matches the folders the document is filed in now.
fn holding(document: &Document) -> laravel::db::Builder {
    FolderDocument::scoped(document.tenant_id)
        .filter(FolderDocument::document_id.eq(document.id) & FolderDocument::deleted_at.is_null())
        .select_column(FolderDocument::folder_id)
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
    /// Whether they may add their own documents to it too.
    #[default]
    pub can_add_documents: bool,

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
    /// Matches shares with the user, or with a group they're in that hasn't been deleted.
    pub fn with(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> Condition {
        let groups = Group::scoped(tenant_id)
            .filter(Group::with_member(tenant_id, user_id))
            .select_column(Group::id);

        FolderShare::user_id.eq(user_id) | FolderShare::group_id.is_in(groups)
    }

    /// Matches shares that still count: with a person, or with a group that hasn't been deleted.
    pub fn live() -> Condition {
        // Only narrows shares that callers have already scoped to one folder.
        let groups = Group::unscoped()
            .filter(Group::deleted_at.is_null())
            .select_column(Group::id);

        FolderShare::user_id.is_not_null() | FolderShare::group_id.is_in(groups)
    }
}

/// Anyone may make private folders. Only the owner changes a folder and who it's shared with;
/// showing it to the whole organization or to groups needs a permission. The owner, and those
/// they let, add documents. Giving a folder a new owner, and seeing any folder's history, needs
/// `folders.reassign`.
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

    /// Renaming, deleting and sharing it, and taking out any of its documents.
    pub fn manage(user: &User, folder: &Folder) -> Access {
        if folder.is_owned_by(user.id) {
            Access::allow()
        } else {
            Access::deny("Only the folder's owner can change it.")
        }
    }

    /// Adding documents to it: its owner, and those it's shared with who may add.
    pub async fn add_documents(user: &User, folder: &Folder) -> laravel::Result<Access> {
        Ok(if folder.accepts_documents_from(user.id).await? {
            Access::allow()
        } else {
            Access::deny("You aren't allowed to add documents to this folder.")
        })
    }

    /// Taking a document out: its owner, or whoever added it while they may still add.
    pub async fn take_out(user: &User, filing: &FolderDocument) -> laravel::Result<Access> {
        let folder = Folder::scoped(filing.tenant_id).find_or_fail(filing.folder_id).await?;
        Ok(
            if folder.is_owned_by(user.id)
                || (filing.added_by_user_id == Some(user.id) && folder.accepts_documents_from(user.id).await?)
            {
                Access::allow()
            } else {
                Access::deny("Only the folder's owner, or whoever added the document, can take it out.")
            },
        )
    }

    pub async fn share_with_organization(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ShareFoldersWithOrganization,
            "You aren't allowed to share folders with the whole organization.",
        )
        .await
    }

    /// Seeing every folder in the organization and giving any of them a new owner.
    pub async fn reassign(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ReassignFolders,
            "You aren't allowed to give folders new owners.",
        )
        .await
    }

    /// The folder's history: its owner, and those allowed to reassign folders.
    pub async fn view_history(user: &User, folder: &Folder) -> laravel::Result<Access> {
        Ok(
            if folder.is_owned_by(user.id)
                || user
                    .has_permission(folder.tenant_id, PermissionName::ReassignFolders)
                    .await?
            {
                Access::allow()
            } else {
                Access::deny("Only the folder's owner, or someone allowed to reassign folders, can see its history.")
            },
        )
    }
}

#[factory(Folder)]
pub struct FolderFactory;

impl FolderFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Folder> {
        create!(Folder {
            tenant: Tenant::factory(),
            owner: User::factory(),
            name: "Contracts",
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |folder, _| folder.tenant_id(tenant_id))
    }

    pub fn owned_by(self, user_id: uuid::Uuid) -> Self {
        self.state(move |folder, _| folder.owner_user_id(user_id))
    }

    pub fn for_organization(self) -> Self {
        self.state(|folder, _| folder.visibility(FolderVisibility::Organization))
    }
}
