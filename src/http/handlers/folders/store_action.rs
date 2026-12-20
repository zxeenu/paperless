use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::SaveFolderRequest;
use crate::messages::Message;
use crate::models::{Folder, FolderLog, User};
use crate::tenancy::current_tenant_id;

/// Creates a private folder. Anyone may.
#[post(path = "/folders", group = Web, body = SaveFolderRequest, responses(StatusCode::FOUND))]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<SaveFolderRequest>,
) -> laravel::Result<HttpResponse> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    let folder = create!(Folder {
        tenant_id: tenant_id,
        owner_user_id: user.id,
        name: request.name.trim(),
    })
    .await?;
    FolderLog::record(&folder, user.id, "folder.created", None).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("folders.theFolderWasCreated", folder = folder.name)),
        )
        .back())
}
