use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{
    Document, DocumentWorkflowAuditLog, DocumentWorkflowComment, DocumentWorkflowLevel, DocumentWorkflowRecall, Tenant,
    User,
};
use model_macros::tenant_owned;

#[tenant_owned]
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

    #[belongs_to]
    pub original_document: BelongsTo<Document>,
    #[belongs_to]
    pub signed_document: BelongsTo<Option<Document>>,
    #[belongs_to]
    pub created_by_user: BelongsTo<User>,
    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub recalled_by_user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub deactivated_by_user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub deleted_by_user: BelongsTo<Option<User>>,

    #[has_many]
    pub levels: HasMany<DocumentWorkflowLevel>,
    #[has_many]
    pub comments: HasMany<DocumentWorkflowComment>,
    #[has_many]
    pub recalls: HasMany<DocumentWorkflowRecall>,
    #[has_many]
    pub audit_logs: HasMany<DocumentWorkflowAuditLog>,
}

impl Hooks for DocumentWorkflow {
    async fn creating(workflow: &mut Draft<Self>) -> laravel::Result<()> {
        if workflow.get(DocumentWorkflow::tenant_id).is_none()
            && let Some(&document_id) = workflow.get(DocumentWorkflow::original_document_id)
        {
            let tenant_id = Document::find_or_fail(document_id).await?.tenant_id;
            workflow.set(DocumentWorkflow::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(DocumentWorkflow)]
pub struct DocumentWorkflowFactory;

impl DocumentWorkflowFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DocumentWorkflow> {
        create!(DocumentWorkflow {
            original_document: Document::factory(),
            created_by_user: User::factory(),
            r#type: "electronic_signature",
            status: "draft",
            max_level: 1i16,
            recall_policy: "owner",
        })
    }

    pub fn started(self) -> Self {
        self.state(|workflow, _| {
            workflow
                .status("pending")
                .current_level(Some(1i16))
                .started_at(Some(laravel::now()))
        })
    }
}
