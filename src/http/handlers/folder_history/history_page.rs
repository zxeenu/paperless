use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{Folder, FolderLog, FolderPolicy, User};

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct FolderHistoryQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderHistoryPageProps {
    pub title: String,
    pub folder: FolderHistorySubject,
    pub entries: Vec<FolderLogEntry>,
    pub current_page: u64,
    pub last_page: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderHistorySubject {
    pub id: uuid::Uuid,
    pub name: String,
    /// Whether it's been deleted, so there's no folder page to go back to.
    pub deleted: bool,
}

/// One change to the folder, as it was recorded.
#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderLogEntry {
    pub id: uuid::Uuid,
    /// Such as `document.added`.
    pub action: String,
    /// What happened, in a few words.
    pub summary: String,
    /// What changed, one line each.
    pub details: Vec<String>,
    /// Who did it, as they were called then.
    pub actor_name: Option<String>,
    /// Who really did it, while impersonating `actor_name`.
    pub impersonator_name: Option<String>,
    pub created_at: String,
}

/// Every change to a folder, newest first: renaming, sharing, its owner, and documents added and
/// taken out. For its owner, and those allowed to reassign folders (`FolderPolicy::view_history`),
/// even once it's deleted.
#[get(
    path = "/folders/{folder}/history",
    group = Web,
    props = FolderHistoryPageProps,
    query = FolderHistoryQuery,
    responses(StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Folder>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(folder): Bound<Folder>,
    Query(_): Query<FolderHistoryQuery>,
) -> laravel::Result<Page> {
    user.authorize(FolderPolicy::view_history, &folder).await?;

    let paginator = FolderLog::scoped(folder.tenant_id)
        .filter(FolderLog::folder_id.eq(folder.id))
        .order_by(FolderLog::created_at.desc())
        .order_by(FolderLog::id.desc())
        .paginate(50)
        .await?;
    let current_page = paginator.current_page();
    let last_page = paginator.last_page();

    Ok(inertia::render(
        "Folders/History",
        FolderHistoryPageProps {
            title: format!("{} history", folder.name),
            folder: FolderHistorySubject {
                id: folder.id,
                name: folder.name,
                deleted: folder.deleted_at.is_some(),
            },
            entries: paginator
                .into_items()
                .iter()
                .map(|log| FolderLogEntry {
                    id: log.id,
                    action: log.action.clone(),
                    summary: log.summary(),
                    details: log.details(),
                    actor_name: log.actor_name.clone(),
                    impersonator_name: log.impersonator_name.clone(),
                    created_at: log.created_at.to_string(),
                })
                .collect(),
            current_page,
            last_page,
        },
    ))
}
