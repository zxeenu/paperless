use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Hooks, model};
use laravel::time::Timestamp;

use crate::tenancy::current_tenant_id;

#[model(hooks)]
pub struct DocumentWorkflow {
    pub id: uuid::Uuid,

    pub original_document_id: uuid::Uuid,
    pub original_document_sha256: Option<String>,

    pub signed_document_id: Option<uuid::Uuid>,
    pub signed_document_sha256: Option<String>,

    pub created_by_user_id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub r#type: String,
    pub status: String,

    pub max_level: i16,
    pub current_level: Option<i16>,

    pub previous_workflow_status: Option<String>,
    pub previous_current_level: Option<i16>,

    pub recall_policy: String,

    pub recalled_at: Option<Timestamp>,
    pub started_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,

    pub recalled_by_user_id: Option<uuid::Uuid>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Hooks for DocumentWorkflow {
    async fn creating(workflow: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(tenant_id) = current_tenant_id() {
            workflow.set(DocumentWorkflow::tenant_id, tenant_id);
        }

        Ok(())
    }
}
