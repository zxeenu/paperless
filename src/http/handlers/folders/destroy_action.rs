use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{Folder, FolderPolicy, User};

/// Deletes a folder. Its documents stay where they were uploaded; nobody sees them through the
/// folder any more. Only its owner may.
#[delete(
    path = "/folders/{folder}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut folder): Bound<Folder>,
) -> laravel::Result<Redirect> {
    folder.ensure_exists()?;
    user.authorize(FolderPolicy::manage, &folder).await?;

    db::transaction(async |_| folder.soft_delete(user.id).await).await?;

    inertia.flash(
        "message",
        Message::info(crate::tr!("folders.theFolderWasDeleted", folder = folder.name)),
    );

    Ok(redirect!(super::folders_page::handler))
}
