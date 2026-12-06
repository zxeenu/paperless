use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{DocumentWorkflowField, DocumentWorkflowLevel, User, UserSignatureDocument};

#[model]
pub struct DocumentWorkflowParticipant {
    pub id: uuid::Uuid,
    pub document_workflow_level_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub user_signature_document_id: Option<uuid::Uuid>,
    pub user_signature_sha256: Option<String>,

    #[default]
    pub status: String,

    pub decision_at: Option<Timestamp>,
    pub rejection_reason: Option<String>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow_level: BelongsTo<DocumentWorkflowLevel>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub user_signature_document: BelongsTo<Option<UserSignatureDocument>>,
    #[belongs_to]
    pub deleted_by_user: BelongsTo<Option<User>>,

    #[has_many]
    pub fields: HasMany<DocumentWorkflowField>,
}

#[factory(DocumentWorkflowParticipant)]
pub struct DocumentWorkflowParticipantFactory;

impl DocumentWorkflowParticipantFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowParticipant> {
        create!(DocumentWorkflowParticipant {
            document_workflow_level: DocumentWorkflowLevel::factory(),
            user: User::factory(),
        })
    }

    pub fn approved(self) -> Self {
        self.state(|participant, _| participant.status("approved").decision_at(Some(laravel::now())))
    }

    pub fn rejected(self) -> Self {
        self.state(|participant, fake| {
            participant
                .status("rejected")
                .decision_at(Some(laravel::now()))
                .rejection_reason(Some(fake.sentence()))
        })
    }
}
