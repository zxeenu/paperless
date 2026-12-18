use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{DocumentWorkflow, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecallStatus {
    Pending,
    Approved,
    Rejected,
    Cancelled,
}

#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowRecall {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,
    pub requested_by_user_id: uuid::Uuid,

    pub reason: Option<String>,

    #[default]
    pub status: RecallStatus,

    pub reviewed_by_user_id: Option<uuid::Uuid>,
    pub reviewed_at: Option<Timestamp>,
    pub review_comment: Option<String>,

    pub completed_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub requested_by_user: BelongsTo<User>,
    #[belongs_to]
    pub reviewed_by_user: BelongsTo<Option<User>>,
}

impl Hooks for DocumentWorkflowRecall {
    async fn creating(recall: &mut Draft<Self>) -> laravel::Result<()> {
        if recall.get(DocumentWorkflowRecall::tenant_id).is_none()
            && let Some(&parent_id) = recall.get(DocumentWorkflowRecall::document_workflow_id)
        {
            // A recall takes its organization from its workflow, so this is how it learns it.
            let tenant_id = DocumentWorkflow::unscoped().find_or_fail(parent_id).await?.tenant_id;
            recall.set(DocumentWorkflowRecall::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(DocumentWorkflowRecall)]
pub struct DocumentWorkflowRecallFactory;

impl DocumentWorkflowRecallFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowRecall> {
        create!(DocumentWorkflowRecall {
            document_workflow: DocumentWorkflow::factory(),
            requested_by_user: User::factory(),
            reason: Some(fake.sentence()),
        })
    }
}
