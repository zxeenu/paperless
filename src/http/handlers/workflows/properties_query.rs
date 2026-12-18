use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::approvals_page::{ApprovalLevel, approval_levels};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    Document, DocumentPolicy, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowPolicy,
    DocumentWorkflowRecall, User, WorkflowStatus, WorkflowType,
};

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowProperties {
    pub id: uuid::Uuid,
    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,
    pub document: WorkflowPropertiesDocument,
    pub created_by_name: String,
    pub created_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub recalled_at: Option<String>,
    pub current_level: Option<i16>,
    pub levels: Vec<ApprovalLevel>,
    /// Signature boxes placed on the document, across every signatory.
    pub box_count: u64,
    pub comment_count: u64,
    /// Requests to recall it, whatever became of them.
    pub recall_count: u64,
    /// Whether its signed copy has been made.
    pub signed: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowPropertiesDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
    /// Whether the viewer may download it.
    pub can_download: bool,
}

/// A workflow at a glance: its document, who started it and when, each level's signatories and
/// where they stand, and how many boxes, comments and recall requests it has. For anyone who may
/// open its approvals page.
#[get(
    path = "/workflows/{document_workflow}/properties",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Json<WorkflowProperties>> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::view, &workflow).await?;

    let levels = approval_levels(workflow.tenant_id, workflow.id).await?;

    let document = Document::scoped(workflow.tenant_id)
        .find_or_fail(workflow.original_document_id)
        .await?;
    let created_by = User::find_or_fail(workflow.created_by_user_id).await?;

    Ok(Json(WorkflowProperties {
        document: WorkflowPropertiesDocument {
            can_download: user.can(DocumentPolicy::download, &document).await?,
            id: document.id,
            original_filename: document.original_filename,
        },
        created_by_name: created_by.name,
        box_count: levels
            .iter()
            .flat_map(|level| &level.approvers)
            .map(|approver| approver.box_count)
            .sum(),
        levels,
        comment_count: DocumentWorkflowComment::scoped(workflow.tenant_id)
            .filter(
                DocumentWorkflowComment::document_workflow_id.eq(workflow.id)
                    & DocumentWorkflowComment::deleted_at.is_null(),
            )
            .count()
            .await?,
        recall_count: DocumentWorkflowRecall::scoped(workflow.tenant_id)
            .filter(DocumentWorkflowRecall::document_workflow_id.eq(workflow.id))
            .count()
            .await?,
        signed: workflow.signed_document_id.is_some(),
        id: workflow.id,
        name: workflow.name.clone(),
        r#type: workflow.r#type,
        status: workflow.status,
        created_at: workflow.created_at.to_string(),
        started_at: workflow.started_at.as_ref().map(ToString::to_string),
        completed_at: workflow.completed_at.as_ref().map(ToString::to_string),
        recalled_at: workflow.recalled_at.as_ref().map(ToString::to_string),
        current_level: workflow.current_level,
    }))
}
