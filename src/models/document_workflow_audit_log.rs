use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{DocumentWorkflow, User};

#[model]
pub struct DocumentWorkflowAuditLog {
    pub id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,

    #[default]
    pub actor_type: String,
    pub user_id: Option<uuid::Uuid>,

    pub action: String,

    pub subject_type: Option<String>,
    pub subject_id: Option<uuid::Uuid>,

    pub metadata: Option<serde_json::Value>,

    pub created_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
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
        self.state(|log, _| log.actor_type("system").user_id(None::<uuid::Uuid>))
    }
}
