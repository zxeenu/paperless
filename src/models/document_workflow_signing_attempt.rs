use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Hooks, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::DocumentWorkflow;

/// What started a try at the signed copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SigningSource {
    /// The queued listener that runs after the final approval, which tries a few times.
    Queue,
    /// Someone pressed Retry on the approvals page.
    Retry,
    /// `signing:check --retry` on the server.
    Check,
}

/// One try at making a workflow's signed copy. Tries that find a copy already made aren't kept.
#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowSigningAttempt {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,

    pub source: SigningSource,
    /// Which of the queue's tries it was; 1 for a retry.
    pub attempt: i32,
    pub requested_by_user_id: Option<uuid::Uuid>,

    pub succeeded: bool,
    pub error: Option<String>,
    /// Whether the queue tries again after this failure. Cleared once it has given up.
    pub will_retry: bool,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
}

impl DocumentWorkflowSigningAttempt {
    /// When making the workflow's signed copy last failed for good: its latest try failed and
    /// nothing will try again. `None` while it's still being made, or once it's made.
    pub async fn gave_up_at(workflow: &DocumentWorkflow) -> laravel::Result<Option<Timestamp>> {
        if workflow.signed_document_id.is_some() {
            return Ok(None);
        }

        let latest = Self::scoped(workflow.tenant_id)
            .filter(Self::document_workflow_id.eq(workflow.id))
            .order_by(Self::created_at.desc())
            .first()
            .await?;

        Ok(latest
            .filter(|attempt| !attempt.succeeded && !attempt.will_retry)
            .map(|attempt| attempt.created_at))
    }
}

impl Hooks for DocumentWorkflowSigningAttempt {
    async fn creating(attempt: &mut Draft<Self>) -> laravel::Result<()> {
        if attempt.get(DocumentWorkflowSigningAttempt::tenant_id).is_none()
            && let Some(&parent_id) = attempt.get(DocumentWorkflowSigningAttempt::document_workflow_id)
        {
            // An attempt takes its organization from its workflow, so this is how it learns it.
            let tenant_id = DocumentWorkflow::unscoped().find_or_fail(parent_id).await?.tenant_id;
            attempt.set(DocumentWorkflowSigningAttempt::tenant_id, tenant_id);
        }

        Ok(())
    }
}
