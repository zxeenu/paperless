use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;
use serde_json::json;

use super::SaveFolderRequest;
use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::user_log::change;
use crate::models::{Folder, FolderLog, FolderPolicy, User};

/// Renames a folder. Only its owner may.
#[patch(
    path = "/folders/{folder}",
    group = Web,
    body = SaveFolderRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut folder): Bound<Folder>,
    request: ValidRequest<SaveFolderRequest>,
) -> laravel::Result<HttpResponse> {
    folder.ensure_exists()?;
    user.authorize(FolderPolicy::manage, &folder).await?;

    let previous = folder.name.clone();
    db::transaction(async |_| {
        folder.update().name(request.name.trim()).await?;
        match change(&previous, &folder.name) {
            Some(renamed) => {
                FolderLog::record(&folder, user.id, "folder.renamed", Some(json!({ "name": renamed }))).await
            }
            None => Ok(()),
        }
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("folders.theFolderIsNow", folder = folder.name)),
        )
        .back())
}
