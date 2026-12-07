use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::impersonation::current_impersonator_id;
use crate::models::{DocumentWorkflow, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditActorType {
    User,
    System,
}

#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowAuditLog {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,

    #[default]
    pub actor_type: AuditActorType,
    pub user_id: Option<uuid::Uuid>,
    /// The real user, when `user_id` was being impersonated.
    pub impersonator_id: Option<uuid::Uuid>,

    pub action: String,

    pub subject_type: Option<String>,
    pub subject_id: Option<uuid::Uuid>,

    pub metadata: Option<serde_json::Value>,

    pub created_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "impersonator_id")]
    pub impersonator: BelongsTo<Option<User>>,
}

impl Hooks for DocumentWorkflowAuditLog {
    async fn creating(log: &mut Draft<Self>) -> laravel::Result<()> {
        if log.get(DocumentWorkflowAuditLog::tenant_id).is_none()
            && let Some(&parent_id) = log.get(DocumentWorkflowAuditLog::document_workflow_id)
        {
            let tenant_id = DocumentWorkflow::find_or_fail(parent_id).await?.tenant_id;
            log.set(DocumentWorkflowAuditLog::tenant_id, tenant_id);
        }

        if log.get(DocumentWorkflowAuditLog::impersonator_id).is_none()
            && let Some(impersonator_id) = current_impersonator_id()
        {
            log.set(DocumentWorkflowAuditLog::impersonator_id, Some(impersonator_id));
        }

        Ok(())
    }
}

#[factory(DocumentWorkflowAuditLog)]
pub struct DocumentWorkflowAuditLogFactory;

impl DocumentWorkflowAuditLogFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowAuditLog> {
        create!(DocumentWorkflowAuditLog {
            document_workflow: DocumentWorkflow::factory(),
            user: User::factory(),
            action: "workflow.created",
        })
    }

    pub fn system(self) -> Self {
        self.state(|log, _| log.actor_type(AuditActorType::System).user_id(None::<uuid::Uuid>))
    }
}
