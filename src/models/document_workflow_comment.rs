use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{DocumentWorkflow, User};

#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowComment {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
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

impl Hooks for DocumentWorkflowComment {
    async fn creating(comment: &mut Draft<Self>) -> laravel::Result<()> {
        if comment.get(DocumentWorkflowComment::tenant_id).is_none()
            && let Some(&parent_id) = comment.get(DocumentWorkflowComment::document_workflow_id)
        {
            // A comment takes its organization from its workflow, so this is how it learns it.
            let tenant_id = DocumentWorkflow::unscoped().find_or_fail(parent_id).await?.tenant_id;
            comment.set(DocumentWorkflowComment::tenant_id, tenant_id);
        }

        Ok(())
    }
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
