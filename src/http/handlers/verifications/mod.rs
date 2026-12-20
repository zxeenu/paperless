//! Checking that a PDF is one Paperless produced. The file is hashed in the browser and only its
//! SHA-256 is sent, so the file never leaves the person's machine. Anyone may ask whether a hash is
//! a signed copy Paperless issued, and learns only when its workflow was approved and whose seal it
//! carries; signed in, they
//! also learn which of their organization's workflows it belongs to (as signed copy or original)
//! when they may see that workflow.

pub mod public_page;
pub mod public_query;
pub mod show_query;
pub mod verifications_page;

use laravel::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::models::{DocumentWorkflow, DocumentWorkflowAuditLog, WorkflowStatus};
use crate::signing::CREATED_ACTION;

/// A signed copy Paperless issued, as anyone may learn of it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct SignedCopyMatch {
    /// When its workflow was approved.
    pub approved_at: Option<String>,
    /// The seal it was issued with, if it was sealed.
    pub seal: Option<SealMatch>,
}

/// Whose seal a signed copy carries: Paperless's own, so it names no organization.
#[derive(Serialize, Deserialize, schemars::JsonSchema)]
pub struct SealMatch {
    pub signer: String,
    /// The SHA-256 fingerprint of the certificate it was sealed with.
    pub certificate_sha256: String,
}

/// `sha256` as stored: 64 lowercase hexadecimal characters. Anything else is `422`.
fn normalized(sha256: &str) -> laravel::Result<String> {
    let sha256 = sha256.trim().to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, crate::tr!("documents.thatIsntASha"));
    }
    Ok(sha256)
}

/// The approved workflow whose signed copy has this hash, in any organization.
async fn signed_copy(sha256: &str) -> laravel::Result<Option<SignedCopyMatch>> {
    // Across organizations on purpose: the answer names none of them, only the approval date.
    let workflow = DocumentWorkflow::unscoped()
        .filter(
            DocumentWorkflow::signed_document_sha256.eq(sha256)
                & DocumentWorkflow::status.eq(WorkflowStatus::Approved)
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflow::completed_at.desc())
        .first()
        .await?;

    let Some(workflow) = workflow else {
        return Ok(None);
    };
    Ok(Some(SignedCopyMatch {
        approved_at: workflow.completed_at.map(|at| at.to_string()),
        seal: seal(&workflow).await?,
    }))
}

/// The seal recorded when the workflow's signed copy was made.
async fn seal(workflow: &DocumentWorkflow) -> laravel::Result<Option<SealMatch>> {
    let made = DocumentWorkflowAuditLog::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowAuditLog::action.eq(CREATED_ACTION),
        )
        .first()
        .await?;

    Ok(made
        .and_then(|entry| entry.metadata)
        .and_then(|metadata| serde_json::from_value(metadata.get("seal")?.clone()).ok()))
}
