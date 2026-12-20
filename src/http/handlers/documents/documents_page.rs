use crate::http::handlers::workflows::readiness::signatories_without_boxes;
use crate::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowPolicy, DynamicPlatformConfig, DynamicTenantConfig,
    Folder, FolderDocument, ScanStatus, User, WorkflowStatus,
};
use crate::tenancy::current_tenant_id;
use laravel::http::StatusCode;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::db::{self, col};
use laravel::http::Query;
use laravel::inertia::{self, Page};

use route_macros::get;
use serde::Serialize;
use std::collections::HashMap;

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct DocumentsQuery {
    #[default = 1]
    pub page: u64,
    /// Opens the upload drawer, for links from elsewhere that start with an upload.
    #[default = false]
    pub upload: bool,
}

#[derive(Serialize, schemars::JsonSchema, Default)]
pub struct DocumentWorkflowCounts {
    pub draft: u64,
    pub pending: u64,
    pub recall_pending: u64,
    pub recalled: u64,
    pub approved: u64,
    pub rejected: u64,
    pub cancelled: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentListItem {
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub content_type: String,
    pub size_bytes: Option<i64>,
    pub sha256: Option<String>,

    pub created_by_user_id: Option<uuid::Uuid>,

    pub upload_started: String,
    pub upload_ended: Option<String>,
    /// Where it stands with the malware scan; it's usable once `upload_ended` is set.
    pub scan_status: ScanStatus,

    pub deactivated_at: Option<String>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<String>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    /// Send back as `version` when editing the document, so stale edits are rejected.
    pub version: i64,

    /// The workflow being built for this document, if any.
    pub draft_workflow_id: Option<uuid::Uuid>,

    /// Whether the viewer may discard that draft: `DocumentWorkflowPolicy::discard`.
    pub can_discard_draft: bool,

    /// Signatories of the draft who still need a signature box before it can start.
    pub draft_signatories_without_boxes: Vec<String>,

    pub workflow_counts: DocumentWorkflowCounts,
    /// Its running or approved workflow (a document has at most one), when the viewer may see
    /// its approvals: `DocumentWorkflowPolicy::view`.
    pub current_workflow_id: Option<uuid::Uuid>,
    /// Which of the folders the viewer may add to the document is in.
    pub folder_ids: Vec<uuid::Uuid>,
}

/// A folder the viewer may add documents to: their own, or one shared with them with leave to add.
#[derive(Serialize, schemars::JsonSchema)]
pub struct FolderOption {
    pub id: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentsPageProps {
    pub title: String,
    pub documents: Vec<DocumentListItem>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
    /// The largest PDF that can be uploaded, so the browser can say so before uploading.
    pub max_upload_bytes: i64,
    /// The folders the viewer may add documents to, by name.
    pub folders: Vec<FolderOption>,
    /// The most days a workflow level may give its signatories (`workflows.max_sla_days`), or
    /// `None` for no limit; the workflow builder offers 3, or this if it's less.
    pub max_sla_days: Option<i16>,
    /// Whether the page opens with the upload drawer showing (`?upload=true`).
    pub opens_upload: bool,
}

#[get(
    path = "/documents",
    group = Web,
    props = DocumentsPageProps,
    query = DocumentsQuery
)]
pub async fn handler(user: Authenticated<User>, Query(params): Query<DocumentsQuery>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    // Each member sees only what they uploaded; documents reach others through workflows.
    let paginator = Document::scoped(tenant_id)
        .filter(
            Document::created_by_user_id.eq(Some(user.id))
                & Document::kind.eq(DocumentKind::Document)
                & Document::deactivated_at.is_null()
                & Document::deleted_at.is_null(),
        )
        .order_by(Document::upload_started.desc())
        .order_by(Document::id.desc())
        .paginate(DynamicTenantConfig::documents_per_page(tenant_id).await?)
        .await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();

    let page_documents = paginator.into_items();

    let document_ids: Vec<uuid::Uuid> = page_documents.iter().map(|document| document.id).collect();

    let drafts = DocumentWorkflow::scoped(tenant_id)
        .filter(
            DocumentWorkflow::original_document_id.is_in(&document_ids)
                & DocumentWorkflow::status.eq(WorkflowStatus::Draft)
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .get()
        .await?;

    let mut discardable = HashMap::new();
    for draft in &drafts {
        discardable.insert(
            draft.original_document_id,
            user.can(DocumentWorkflowPolicy::discard, draft).await?,
        );
    }

    let mut draft_workflow_ids: HashMap<uuid::Uuid, uuid::Uuid> = drafts
        .into_iter()
        .map(|workflow| (workflow.original_document_id, workflow.id))
        .collect();

    let draft_ids: Vec<uuid::Uuid> = draft_workflow_ids.values().copied().collect();
    let mut missing_boxes = signatories_without_boxes(tenant_id, &draft_ids).await?;

    let mut workflow_counts = workflow_counts_by_document(tenant_id, &document_ids).await?;

    let mut current_workflow_ids = HashMap::new();
    for workflow in DocumentWorkflow::scoped(tenant_id)
        .filter(
            DocumentWorkflow::original_document_id.is_in(&document_ids)
                & DocumentWorkflow::status.is_in([
                    WorkflowStatus::Pending,
                    WorkflowStatus::RecallPending,
                    WorkflowStatus::Approved,
                ])
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .get()
        .await?
    {
        if user.can(DocumentWorkflowPolicy::view, &workflow).await? {
            current_workflow_ids.insert(workflow.original_document_id, workflow.id);
        }
    }

    let folders = Folder::scoped(tenant_id)
        .filter(Folder::addable_by(tenant_id, user.id))
        .order_by(Folder::name.asc())
        .get()
        .await?;
    let folder_ids: Vec<uuid::Uuid> = folders.iter().map(|folder| folder.id).collect();
    let filings = FolderDocument::scoped(tenant_id)
        .filter(
            FolderDocument::folder_id.is_in(&folder_ids)
                & FolderDocument::document_id.is_in(&document_ids)
                & FolderDocument::deleted_at.is_null(),
        )
        .get()
        .await?;

    let documents = page_documents
        .into_iter()
        .map(|document| DocumentListItem {
            id: document.id,
            original_filename: document.original_filename,
            content_type: document.content_type,
            size_bytes: document.size_bytes,
            sha256: document.sha256,

            created_by_user_id: document.created_by_user_id,

            upload_started: document.upload_started.to_string(),
            upload_ended: document.upload_ended.map(|date| date.to_string()),
            scan_status: document.scan_status,

            deactivated_at: document.deactivated_at.map(|date| date.to_string()),
            deactivated_by_user_id: document.deactivated_by_user_id,

            deleted_at: document.deleted_at.map(|date| date.to_string()),
            deleted_by_user_id: document.deleted_by_user_id,

            version: document.version,

            draft_signatories_without_boxes: draft_workflow_ids
                .get(&document.id)
                .and_then(|draft_id| missing_boxes.remove(draft_id))
                .unwrap_or_default(),
            can_discard_draft: discardable.remove(&document.id).unwrap_or_default(),
            draft_workflow_id: draft_workflow_ids.remove(&document.id),

            workflow_counts: workflow_counts.remove(&document.id).unwrap_or_default(),
            current_workflow_id: current_workflow_ids.remove(&document.id),
            folder_ids: filings
                .iter()
                .filter(|filing| filing.document_id == document.id)
                .map(|filing| filing.folder_id)
                .collect(),
        })
        .collect();

    // Keep the paginator's page selection in sync with the query string.
    let _requested_page = params.page;

    Ok(inertia::render(
        "Documents/Index",
        DocumentsPageProps {
            title: "Documents".to_string(),
            documents,
            current_page,
            last_page,
            per_page,
            total,
            max_upload_bytes: DynamicPlatformConfig::max_pdf_upload_bytes().await?,
            folders: folders
                .into_iter()
                .map(|folder| FolderOption {
                    id: folder.id,
                    name: folder.name,
                })
                .collect(),
            max_sla_days: DynamicTenantConfig::max_sla_days(tenant_id).await?,
            opens_upload: params.upload,
        },
    ))
}

/// How many workflows each document has in each status.
pub(crate) async fn workflow_counts_by_document(
    tenant_id: uuid::Uuid,
    document_ids: &[uuid::Uuid],
) -> laravel::Result<HashMap<uuid::Uuid, DocumentWorkflowCounts>> {
    let rows: Vec<(uuid::Uuid, WorkflowStatus, u64)> = db::table("document_workflows")
        .select(("original_document_id", "status", col("*").count()))
        .filter(
            col("tenant_id").eq(tenant_id)
                & col("original_document_id").is_in(document_ids)
                & col("deleted_at").is_null(),
        )
        .group_by(["original_document_id", "status"])
        .get()
        .await?;

    let mut workflow_counts: HashMap<uuid::Uuid, DocumentWorkflowCounts> = HashMap::new();

    for (document_id, status, count) in rows {
        let counts = workflow_counts.entry(document_id).or_default();

        match status {
            WorkflowStatus::Draft => counts.draft = count,
            WorkflowStatus::Pending => counts.pending = count,
            WorkflowStatus::RecallPending => counts.recall_pending = count,
            WorkflowStatus::Recalled => counts.recalled = count,
            WorkflowStatus::Approved => counts.approved = count,
            WorkflowStatus::Rejected => counts.rejected = count,
            WorkflowStatus::Cancelled => counts.cancelled = count,
        }
    }

    Ok(workflow_counts)
}
