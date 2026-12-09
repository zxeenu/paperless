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
use crate::models::{Folder, FolderPolicy, FolderShare, FolderVisibility, Group, TenantUser, User};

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
}

/// Shares a folder with exactly the chosen members and groups, and with the whole organization or
/// not. Only its owner may. Anyone may share with members; showing it to the organization needs
/// `folders.share_organization`, and adding a group needs `folders.share_groups` and to be
/// allowed that group. Taking any of them off needs nothing.
#[put(
    path = "/folders/{folder}/sharing",
    group = Web,
    body = UpdateFolderSharingRequest,
    responses(302, 403, 404),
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

    let shared_groups = FolderShare::query()
        .filter(FolderShare::folder_id.eq(folder.id))
        .pluck(FolderShare::group_id)
        .await?;
    let added_groups: Vec<uuid::Uuid> = request
        .group_ids
        .iter()
        .filter(|id| !shared_groups.contains(&Some(**id)))
        .copied()
        .collect();
    if !added_groups.is_empty() {
        user.authorize(FolderPolicy::share_with_groups, ()).await?;
    }

    ensure_recipients(&user, &folder, &request.user_ids, &added_groups).await?;

    db::transaction(async |_| {
        folder.update().visibility(request.visibility).await?;
        folder.sync_shares(&request.user_ids, &request.group_ids, user.id).await
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("Sharing for {} was saved.", folder.name)),
        )
        .back())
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
        .any(|id| *id == folder.created_by_user_id || !members.contains(id))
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
