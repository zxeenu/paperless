use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::put;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Folder, FolderLog, FolderPolicy, FolderShare, FolderVisibility, Group, Shares, TenantUser, User};

/// Who a folder is shared with, as the sharing form sends it.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateFolderSharingRequest {
    pub visibility: FolderVisibility,
    #[serde(default)]
    #[validate(distinct)]
    pub user_ids: Vec<uuid::Uuid>,
    #[serde(default)]
    #[validate(distinct)]
    pub group_ids: Vec<uuid::Uuid>,
    /// Of `user_ids`, those who may add their own documents.
    #[serde(default)]
    #[validate(distinct)]
    pub adding_user_ids: Vec<uuid::Uuid>,
    /// Of `group_ids`, those whose members may add their own documents.
    #[serde(default)]
    #[validate(distinct)]
    pub adding_group_ids: Vec<uuid::Uuid>,
    /// Whether everyone who can see it may also see the approvals of workflows on its documents.
    #[serde(default)]
    pub show_workflows: bool,
}

/// Shares a folder with exactly the chosen members and groups, lets exactly the chosen ones add
/// documents, shows its documents' workflows or not, and shares it with the whole organization or
/// not. Only its owner may. Anyone may share with members; showing it to the organization needs
/// `folders.share_organization`, and adding a group needs an admin to have allowed them that
/// group. Taking any of them off needs nothing. The change is recorded in the folder's history.
#[put(
    path = "/folders/{folder}/sharing",
    group = Web,
    body = UpdateFolderSharingRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut folder): Bound<Folder>,
    request: ValidRequest<UpdateFolderSharingRequest>,
) -> laravel::Result<HttpResponse> {
    folder.ensure_exists()?;
    user.authorize(FolderPolicy::manage, &folder).await?;

    if request.visibility == FolderVisibility::Organization && folder.visibility != FolderVisibility::Organization {
        user.authorize(FolderPolicy::share_with_organization, ()).await?;
    }

    let shared_groups = FolderShare::scoped(folder.tenant_id)
        .filter(FolderShare::folder_id.eq(folder.id))
        .pluck(FolderShare::group_id)
        .await?;
    let added_groups: Vec<uuid::Uuid> = request
        .group_ids
        .iter()
        .filter(|id| !shared_groups.contains(&Some(**id)))
        .copied()
        .collect();
    ensure_recipients(&user, &folder, &request.user_ids, &added_groups).await?;
    ensure_adders_shared(&request)?;

    let shares = Shares {
        user_ids: request.user_ids.clone(),
        group_ids: request.group_ids.clone(),
        adding_user_ids: request.adding_user_ids.clone(),
        adding_group_ids: request.adding_group_ids.clone(),
    };
    db::transaction(async |_| {
        let before = folder.sharing_snapshot().await?;
        folder
            .update()
            .visibility(request.visibility)
            .show_workflows(request.show_workflows)
            .await?;
        folder.sync_shares(&shares, user.id).await?;

        match before.changes(&folder.sharing_snapshot().await?) {
            Some(changes) => FolderLog::record(&folder, user.id, "sharing.updated", Some(changes)).await,
            None => Ok(()),
        }
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("Sharing for {} was saved.", folder.name)),
        )
        .back())
}

/// Only people and groups it's shared with may be let add documents.
fn ensure_adders_shared(request: &UpdateFolderSharingRequest) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    if request.adding_user_ids.iter().any(|id| !request.user_ids.contains(id)) {
        errors.add("adding_user_ids", "Only people it's shared with can add documents.");
    }
    if request
        .adding_group_ids
        .iter()
        .any(|id| !request.group_ids.contains(id))
    {
        errors.add("adding_group_ids", "Only groups it's shared with can add documents.");
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// Members must belong to the organization and not be the owner; added groups must be ones the
/// owner may share with.
async fn ensure_recipients(
    user: &User,
    folder: &Folder,
    user_ids: &[uuid::Uuid],
    added_groups: &[uuid::Uuid],
) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    let members = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(folder.tenant_id) & TenantUser::user_id.is_in(user_ids))
        .pluck(TenantUser::user_id)
        .await?;
    if user_ids
        .iter()
        .any(|id| *id == folder.owner_user_id || !members.contains(id))
    {
        errors.add(
            "user_ids",
            "Folders can only be shared with other members of the organization.",
        );
    }

    let shareable = Group::shareable_by(user, folder.tenant_id).await?;
    if added_groups
        .iter()
        .any(|id| !shareable.iter().any(|group| group.id == *id))
    {
        errors.add("group_ids", "You aren't allowed to share with one of these groups.");
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}
