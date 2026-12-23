use std::collections::HashMap;

use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, Hooks, IntoCreate, Relation as _, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{
    DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel, TenantUser, User, UserSignatureDocument,
    WorkflowLevelStatus, WorkflowStatus,
};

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

/// Why a signatory still in a workflow can't sign it any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CantSign {
    /// They were removed from the organization.
    NotMember,
    /// Their account was disabled.
    Disabled,
}

impl CantSign {
    pub fn describe(self) -> &'static str {
        match self {
            Self::NotMember => "workflows.cantSign.notMember",
            Self::Disabled => "workflows.cantSign.disabled",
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
    /// Their name in the organization's other languages when they decided, by language code
    /// (`{"dv": "…"}`); `None` when there were none.
    pub decided_aliases: Option<serde_json::Value>,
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
    /// The workflow's signatories, at any level, leaving out removed ones.
    pub fn of_workflow(workflow: &DocumentWorkflow) -> laravel::db::Builder<Self> {
        let levels = DocumentWorkflowLevel::scoped(workflow.tenant_id)
            .filter(
                DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                    & DocumentWorkflowLevel::deleted_at.is_null(),
            )
            .select_column(DocumentWorkflowLevel::id);

        Self::scoped(workflow.tenant_id)
            .filter(Self::document_workflow_level_id.is_in(levels) & Self::deleted_at.is_null())
    }

    /// Whether they're still to decide: they haven't, and weren't removed.
    pub fn is_undecided(&self) -> bool {
        self.status == ParticipantStatus::Pending && self.deleted_at.is_none()
    }

    /// Whether they're still to decide in `level`, their level, and it hasn't finished: the
    /// signatories who can be removed (if someone else is in it,
    /// [`DocumentWorkflow::ensure_can_remove`]) or can't sign any more.
    pub fn is_waiting_in(&self, level: &DocumentWorkflowLevel) -> bool {
        self.is_undecided() && self.document_workflow_level_id == level.id && level.is_open()
    }

    /// The signatory's name and email, as they were when they decided; their current ones until
    /// then. Needs `user` loaded.
    pub fn signatory(&self) -> (String, String) {
        match (&self.decided_name, &self.decided_email) {
            (Some(name), Some(email)) => (name.clone(), email.clone()),
            _ => (self.user.name.clone(), self.user.email.clone()),
        }
    }

    /// Why each of `users` can't sign in the organization any more, by user id. Those who still
    /// can are left out.
    pub async fn cant_sign(tenant_id: uuid::Uuid, users: &[&User]) -> laravel::Result<HashMap<uuid::Uuid, CantSign>> {
        let user_ids: Vec<uuid::Uuid> = users.iter().map(|user| user.id).collect();
        let members = TenantUser::members_among(tenant_id, &user_ids).await?;

        Ok(users
            .iter()
            .filter_map(|user| {
                let reason = if !members.contains(&user.id) {
                    CantSign::NotMember
                } else if user.is_disabled() {
                    CantSign::Disabled
                } else {
                    return None;
                };
                Some((user.id, reason))
            })
            .collect())
    }

    /// Where `user_id` still has to sign in the organization's running workflows: their undecided
    /// places in levels that haven't finished, with the level and its workflow loaded.
    pub async fn awaiting(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<Vec<Self>> {
        Self::scoped(tenant_id)
            .filter(
                Self::document_workflow_level_id.is_in(running_levels(
                    tenant_id,
                    &[WorkflowLevelStatus::Active, WorkflowLevelStatus::Pending],
                )) & Self::user_id.eq(user_id)
                    & Self::status.eq(ParticipantStatus::Pending)
                    & Self::deleted_at.is_null(),
            )
            .with(Self::document_workflow_level.with(DocumentWorkflowLevel::document_workflow))
            .get()
            .await
    }

    /// Undecided signatories in the active level of the organization's running workflows who
    /// can't sign any more, so each such workflow waits until someone changes its signatories.
    /// With the user, level and workflow loaded.
    pub async fn stranded(tenant_id: uuid::Uuid) -> laravel::Result<Vec<(Self, CantSign)>> {
        let waiting = Self::scoped(tenant_id)
            .filter(
                Self::document_workflow_level_id.is_in(running_levels(tenant_id, &[WorkflowLevelStatus::Active]))
                    & Self::status.eq(ParticipantStatus::Pending)
                    & Self::deleted_at.is_null(),
            )
            .with((
                Self::user,
                Self::document_workflow_level.with(DocumentWorkflowLevel::document_workflow),
            ))
            .get()
            .await?;

        let users: Vec<&User> = waiting.iter().map(|participant| &*participant.user).collect();
        let cant_sign = Self::cant_sign(tenant_id, &users).await?;

        Ok(waiting
            .into_iter()
            .filter_map(|participant| {
                let reason = *cant_sign.get(&participant.user_id)?;
                Some((participant, reason))
            })
            .collect())
    }
}

/// The ids of the levels, in one of `statuses`, of the organization's running workflows, as a
/// subquery.
fn running_levels(tenant_id: uuid::Uuid, statuses: &[WorkflowLevelStatus]) -> laravel::db::Builder {
    let workflows = DocumentWorkflow::scoped(tenant_id)
        .filter(
            DocumentWorkflow::deleted_at.is_null()
                & DocumentWorkflow::status.is_in([WorkflowStatus::Pending, WorkflowStatus::RecallPending]),
        )
        .select_column(DocumentWorkflow::id);

    DocumentWorkflowLevel::scoped(tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.is_in(workflows)
                & DocumentWorkflowLevel::status.is_in(statuses.iter().copied())
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .select_column(DocumentWorkflowLevel::id)
}

impl Hooks for DocumentWorkflowParticipant {
    async fn creating(participant: &mut Draft<Self>) -> laravel::Result<()> {
        if participant.get(DocumentWorkflowParticipant::tenant_id).is_none()
            && let Some(&parent_id) = participant.get(DocumentWorkflowParticipant::document_workflow_level_id)
        {
            // A signatory takes its organization from its level, so this is how it learns it.
            let tenant_id = DocumentWorkflowLevel::unscoped()
                .find_or_fail(parent_id)
                .await?
                .tenant_id;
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
