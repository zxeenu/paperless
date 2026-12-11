use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use laravel::queue::Queueable;
use serde::{Deserialize, Serialize};

use crate::models::DocumentWorkflowParticipant;

/// Every signatory approved the workflow, so its signed copy can be made.
#[derive(Event, Queueable, Serialize, Deserialize)]
pub struct WorkflowApproved {
    pub workflow_id: uuid::Uuid,
}

/// Something about a workflow changed (each change writes an audit entry), so pages showing it
/// can refresh. Only its id goes out; each page reloads what its viewer may see.
#[derive(Event)]
#[event(broadcast(presence = "tenants.{tenant_id}.workflows"))]
pub struct WorkflowChanged {
    pub workflow_id: uuid::Uuid,
    /// Picks the channel; the browser already knows which organization it's in.
    #[event(skip)]
    pub tenant_id: uuid::Uuid,
}

impl WorkflowChanged {
    /// Announces every running workflow of the organization that `user_id` still has to sign,
    /// after whether they can sign changed (they left or rejoined it, or their account was
    /// disabled or enabled again). That writes no audit entry, so nothing else announces it. Run
    /// after the change is saved; a failure is only logged, since the change stands either way.
    pub async fn announce_for_signatory(tenant_id: uuid::Uuid, user_id: uuid::Uuid) {
        if let Err(error) = Self::announce_waiting_on(tenant_id, user_id).await {
            tracing::error!(%error, %tenant_id, %user_id, "Failed to announce workflows waiting on a signatory");
        }
    }

    async fn announce_waiting_on(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<()> {
        let mut workflow_ids: Vec<uuid::Uuid> = DocumentWorkflowParticipant::awaiting(tenant_id, user_id)
            .await?
            .iter()
            .map(|participant| participant.document_workflow_level.document_workflow_id)
            .collect();
        workflow_ids.sort();
        workflow_ids.dedup();

        for workflow_id in workflow_ids {
            WorkflowChanged { workflow_id, tenant_id }.dispatch().await?;
        }

        Ok(())
    }
}
