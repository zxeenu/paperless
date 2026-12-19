use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::middleware::Throttle;
use laravel::http::{Json, StatusCode};
use laravel::routing::Params;
use route_macros::get;
use serde::Serialize;

use super::{SignedCopyMatch, normalized, signed_copy};
use crate::models::{Document, DocumentWorkflow, DocumentWorkflowPolicy, User, WorkflowStatus};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct VerificationResponse {
    /// Set when the file is a signed copy Paperless issued, in any organization.
    pub signed_copy: Option<SignedCopyMatch>,
    /// This organization's workflows the file belongs to that the member may see, newest first.
    pub workflows: Vec<VerifiedWorkflow>,
}

#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatchedFile {
    /// The copy Paperless issued once the workflow was approved.
    SignedCopy,
    /// The document the workflow was started on, as it was when it started.
    Original,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct VerifiedWorkflow {
    pub id: uuid::Uuid,
    pub name: String,
    pub document_name: String,
    pub matched: MatchedFile,
    pub status: WorkflowStatus,
    pub started_at: Option<String>,
    pub approved_at: Option<String>,
}

/// What a SHA-256 is, for a member: whether it's a signed copy Paperless issued, and which of this
/// organization's workflows it's the signed copy or original of, among those they may see.
#[get(
    path = "/verifications/{sha256}",
    group = Web,
    responses(StatusCode::OK, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(Throttle::per_minute(30).bucket("verifications"))
)]
pub async fn handler(
    user: Authenticated<User>,
    Params(sha256): Params<String>,
) -> laravel::Result<Json<VerificationResponse>> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let sha256 = normalized(&sha256)?;

    let candidates = DocumentWorkflow::scoped(tenant_id)
        .filter(
            (DocumentWorkflow::signed_document_sha256.eq(&sha256)
                | DocumentWorkflow::original_document_sha256.eq(&sha256))
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .with(DocumentWorkflow::original_document)
        .order_by(DocumentWorkflow::created_at.desc())
        .get()
        .await?;

    let mut workflows = Vec::new();
    for workflow in candidates {
        if !user.can(DocumentWorkflowPolicy::view, &workflow).await? {
            continue;
        }
        let document: &Document = &workflow.original_document;
        workflows.push(VerifiedWorkflow {
            id: workflow.id,
            name: workflow.name.clone(),
            document_name: document.original_filename.clone(),
            matched: if workflow.signed_document_sha256.as_deref() == Some(sha256.as_str()) {
                MatchedFile::SignedCopy
            } else {
                MatchedFile::Original
            },
            status: workflow.status,
            started_at: workflow.started_at.map(|at| at.to_string()),
            approved_at: workflow.completed_at.map(|at| at.to_string()),
        });
    }

    Ok(Json(VerificationResponse {
        signed_copy: signed_copy(&sha256).await?,
        workflows,
    }))
}
