use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::documents_page::{DocumentWorkflowCounts, workflow_counts_by_document};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    Document, DocumentDownload, DocumentPolicy, DocumentWorkflow, DocumentWorkflowPolicy, Folder, FolderDocument, User,
    WorkflowStatus,
};

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentProperties {
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub content_type: String,
    pub size_bytes: Option<i64>,
    pub sha256: Option<String>,
    pub uploader_name: Option<String>,
    pub upload_started: String,
    pub upload_ended: Option<String>,
    /// Every workflow the document has been in, by status.
    pub workflow_counts: DocumentWorkflowCounts,
    /// Those workflows, newest first.
    pub workflows: Vec<DocumentWorkflowSummary>,
    /// The folders it's in that the viewer can see.
    pub folders: Vec<DocumentFolderSummary>,
    /// Who opened or downloaded it or its signed copies, newest first and at most
    /// [`MAX_DOWNLOADS_SHOWN`]; `None` when the viewer may not see that.
    pub downloads: Option<Vec<DocumentDownloadEntry>>,
}

/// The most download log entries the properties show.
const MAX_DOWNLOADS_SHOWN: u64 = 50;

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentDownloadEntry {
    pub id: uuid::Uuid,
    pub user_name: Option<String>,
    pub impersonator_name: Option<String>,
    pub action: String,
    /// Whether it was a signed copy rather than the original.
    pub signed_copy: bool,
    pub filename: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentWorkflowSummary {
    pub id: uuid::Uuid,
    pub name: String,
    pub status: WorkflowStatus,
    pub created_at: String,
    /// Whether the viewer may open its approvals page.
    pub can_view: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentFolderSummary {
    pub id: uuid::Uuid,
    pub name: String,
    pub owner_name: String,
    pub owned: bool,
}

/// A document's details, the workflows it has been in, and the folders it's in, for anyone who
/// may download it.
#[get(
    path = "/documents/{document}/properties",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<Document>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(document): Bound<Document>,
) -> laravel::Result<Json<DocumentProperties>> {
    document.ensure_is_document()?;
    user.authorize(DocumentPolicy::download, &document).await?;

    let uploader = match document.created_by_user_id {
        Some(id) => User::find(id).await?,
        None => None,
    };

    let mut workflows = Vec::new();
    for workflow in DocumentWorkflow::scoped(document.tenant_id)
        .filter(DocumentWorkflow::original_document_id.eq(document.id) & DocumentWorkflow::deleted_at.is_null())
        .order_by(DocumentWorkflow::created_at.desc())
        .get()
        .await?
    {
        workflows.push(DocumentWorkflowSummary {
            can_view: user.can(DocumentWorkflowPolicy::view, &workflow).await?,
            id: workflow.id,
            name: workflow.name,
            status: workflow.status,
            created_at: workflow.created_at.to_string(),
        });
    }

    let filed_in = FolderDocument::scoped(document.tenant_id)
        .filter(FolderDocument::document_id.eq(document.id) & FolderDocument::deleted_at.is_null())
        .select_column(FolderDocument::folder_id);
    let folders = Folder::scoped(document.tenant_id)
        .filter(Folder::id.is_in(filed_in) & Folder::visible_to(document.tenant_id, user.id))
        .with(Folder::created_by_user)
        .order_by(Folder::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|folder| DocumentFolderSummary {
            owned: folder.is_owned_by(user.id),
            owner_name: folder.created_by_user.name.clone(),
            id: folder.id,
            name: folder.name,
        })
        .collect();

    let downloads = if user.can(DocumentPolicy::view_downloads, &document).await? {
        let entries = DocumentDownload::query()
            .filter(DocumentDownload::original_document_id.eq(document.id))
            .order_by(DocumentDownload::created_at.desc())
            .limit(MAX_DOWNLOADS_SHOWN)
            .get()
            .await?;
        Some(
            entries
                .into_iter()
                .map(|entry| DocumentDownloadEntry {
                    signed_copy: entry.is_signed_copy(),
                    id: entry.id,
                    user_name: entry.user_name,
                    impersonator_name: entry.impersonator_name,
                    action: entry.action,
                    filename: entry.filename,
                    ip_address: entry.ip_address,
                    user_agent: entry.user_agent,
                    created_at: entry.created_at.to_string(),
                })
                .collect(),
        )
    } else {
        None
    };

    Ok(Json(DocumentProperties {
        downloads,
        workflow_counts: workflow_counts_by_document(document.tenant_id, &[document.id])
            .await?
            .remove(&document.id)
            .unwrap_or_default(),
        id: document.id,
        original_filename: document.original_filename,
        content_type: document.content_type,
        size_bytes: document.size_bytes,
        sha256: document.sha256,
        uploader_name: uploader.map(|uploader| uploader.name),
        upload_started: document.upload_started.to_string(),
        upload_ended: document.upload_ended.map(|date| date.to_string()),
        workflows,
        folders,
    }))
}
