use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::SaveFolderRequest;
use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{Folder, FolderPolicy, User};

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

    folder.update().name(request.name.trim()).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The folder is now called {}.", folder.name)),
        )
        .back())
}
