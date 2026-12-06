use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{DocumentWorkflow, User};

#[model]
pub struct DocumentWorkflowRecall {
    pub id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,
    pub requested_by_user_id: uuid::Uuid,

    pub reason: Option<String>,

    #[default]
    pub status: String,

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
