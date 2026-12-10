use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::documents_page::{DocumentWorkflowCounts, workflow_counts_by_document};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    Document, DocumentPolicy, DocumentWorkflow, DocumentWorkflowPolicy, Folder, FolderDocument, User, WorkflowStatus,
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
    for workflow in DocumentWorkflow::query()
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

    let filed_in = FolderDocument::query()
        .filter(FolderDocument::document_id.eq(document.id) & FolderDocument::deleted_at.is_null())
        .select_column(FolderDocument::folder_id);
    let folders = Folder::query()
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

    Ok(Json(DocumentProperties {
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
