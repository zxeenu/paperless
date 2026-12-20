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
use crate::models::{Folder, FolderPolicy, TenantUser, User};

/// Who a folder goes to, as the change-owner form sends it.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateFolderOwnerRequest {
    #[validate(required)]
    pub user_id: uuid::Uuid,
}

/// Gives a folder to another member, at once. For those allowed to reassign folders
/// (`folders.reassign`), such as when its owner leaves. The previous owner keeps only what other
/// shares show them; the change is recorded in the folder's history.
#[put(
    path = "/folders/{folder}/owner",
    group = Web,
    body = UpdateFolderOwnerRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut folder): Bound<Folder>,
    request: ValidRequest<UpdateFolderOwnerRequest>,
) -> laravel::Result<HttpResponse> {
    folder.ensure_exists()?;
    user.authorize(FolderPolicy::reassign, ()).await?;

    let mut errors = InvalidInput::new();
    if request.user_id == folder.owner_user_id {
        errors.add("user_id", crate::tr!("folders.theyAlreadyOwnIt"));
    } else if !TenantUser::is_member(folder.tenant_id, request.user_id).await? {
        errors.add("user_id", crate::tr!("folders.foldersCanOnlyBeGiven"));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    db::transaction(async |_| folder.change_owner(request.user_id, user.id).await).await?;
    let owner = User::find_or_fail(request.user_id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("folders.nowOwns2", owner = owner.name, folder = folder.name)),
        )
        .back())
}
