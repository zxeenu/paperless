use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{DocumentWorkflow, User};

#[model]
pub struct DocumentWorkflowComment {
    pub id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub body: String,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub deleted_by_user: BelongsTo<Option<User>>,
}

#[factory(DocumentWorkflowComment)]
pub struct DocumentWorkflowCommentFactory;

impl DocumentWorkflowCommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowComment> {
        create!(DocumentWorkflowComment {
            document_workflow: DocumentWorkflow::factory(),
            user: User::factory(),
            body: fake.paragraph(),
        })
    }
}
