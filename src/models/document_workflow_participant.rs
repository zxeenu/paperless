use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{DocumentWorkflowField, DocumentWorkflowLevel, User, UserSignatureDocument};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantStatus {
    Pending,
    Approved,
    Rejected,
}

/// How a signatory proved it was them when they approved or rejected, beyond being signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IdentityConfirmation {
    /// A code from their authenticator app.
    TwoFactor,
    /// Their password, for someone without two-factor sign-in.
    Password,
}

impl IdentityConfirmation {
    /// For the signed copy's audit trail: "Confirmed with …".
    pub fn describe(self) -> &'static str {
        match self {
            Self::TwoFactor => "a two-factor code",
            Self::Password => "their password",
        }
    }
}

#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowParticipant {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_level_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub user_signature_document_id: Option<uuid::Uuid>,
    pub user_signature_sha256: Option<String>,

    #[default]
    pub status: ParticipantStatus,

    pub decision_at: Option<Timestamp>,
    /// The signatory's name and email when they decided, kept because either can change later.
    pub decided_name: Option<String>,
    pub decided_email: Option<String>,
    pub rejection_reason: Option<String>,
    /// How they proved it was them when deciding; `None` for not at all.
    pub identity_confirmed_with: Option<IdentityConfirmation>,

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

impl DocumentWorkflowParticipant {
    /// The signatory's name and email, as they were when they decided; their current ones until
    /// then. Needs `user` loaded.
    pub fn signatory(&self) -> (String, String) {
        match (&self.decided_name, &self.decided_email) {
            (Some(name), Some(email)) => (name.clone(), email.clone()),
            _ => (self.user.name.clone(), self.user.email.clone()),
        }
    }
}

impl Hooks for DocumentWorkflowParticipant {
    async fn creating(participant: &mut Draft<Self>) -> laravel::Result<()> {
        if participant.get(DocumentWorkflowParticipant::tenant_id).is_none()
            && let Some(&parent_id) = participant.get(DocumentWorkflowParticipant::document_workflow_level_id)
        {
            let tenant_id = DocumentWorkflowLevel::find_or_fail(parent_id).await?.tenant_id;
            participant.set(DocumentWorkflowParticipant::tenant_id, tenant_id);
        }

        Ok(())
    }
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
        self.state(|participant, _| {
            participant
                .status(ParticipantStatus::Approved)
                .decision_at(Some(laravel::now()))
        })
    }

    pub fn rejected(self) -> Self {
        self.state(|participant, fake| {
            participant
                .status(ParticipantStatus::Rejected)
                .decision_at(Some(laravel::now()))
                .rejection_reason(Some(fake.sentence()))
        })
    }
}
