use laravel::Enum;
use laravel::auth::{Access, policy};
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::permission::allow_with;
use crate::models::{
    Document, DocumentWorkflowAuditLog, DocumentWorkflowComment, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowRecall, PermissionName, Tenant, User,
};
use model_macros::{tenant_owned, versioned};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowType {
    ElectronicSignature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStatus {
    Draft,
    Pending,
    RecallPending,
    Approved,
    Rejected,
    Recalled,
    Cancelled,
}

impl WorkflowStatus {
    /// While a document has a workflow in one of these, it can't start another: an ongoing
    /// workflow blocks until it finishes, and an approved one blocks for good.
    pub const BLOCKS_NEW_WORKFLOW: [Self; 4] = [Self::Draft, Self::Pending, Self::RecallPending, Self::Approved];
}

/// Who may recall a running workflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecallPolicy {
    Owner,
    Permission,
    Approval,
}

#[tenant_owned]
#[versioned]
#[model(hooks)]
pub struct DocumentWorkflow {
    pub id: uuid::Uuid,

    pub original_document_id: uuid::Uuid,
    pub original_document_sha256: Option<String>,

    pub signed_document_id: Option<uuid::Uuid>,
    pub signed_document_sha256: Option<String>,

    pub created_by_user_id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,

    pub max_level: i16,
    pub current_level: Option<i16>,

    pub previous_workflow_status: Option<WorkflowStatus>,
    pub previous_current_level: Option<i16>,

    pub recall_policy: RecallPolicy,

    pub recalled_at: Option<Timestamp>,
    pub started_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,

    pub recalled_by_user_id: Option<uuid::Uuid>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    #[default]
    pub version: i64,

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

// Who may see or act on a workflow. Policies will widen these, such as for department heads.
impl DocumentWorkflow {
    pub fn is_started_by(&self, user_id: uuid::Uuid) -> bool {
        self.created_by_user_id == user_id
    }

    /// Whether the user started the workflow or signs in it, at any level.
    pub async fn involves(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Ok(self.is_started_by(user_id) || signs_in_any(&[self.id], user_id).await?)
    }
}

pub struct DocumentWorkflowPolicy;

#[policy]
impl DocumentWorkflowPolicy {
    /// Seeing every workflow in the current tenant, not only ones the user started or signs in.
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ViewAnyWorkflow,
            "You aren't allowed to see every workflow in the organization.",
        )
        .await
    }

    /// Only the creator may change a workflow, place its signature boxes, or start it.
    pub fn update(user: &User, workflow: &DocumentWorkflow) -> Access {
        if workflow.is_started_by(user.id) {
            Access::allow()
        } else {
            Access::deny("Only the workflow's creator can change or start it.")
        }
    }

    /// Making the signed copy of an approved workflow when it wasn't made: its creator, or anyone
    /// holding `electronic_signatures.retry` in its tenant.
    pub async fn retry_signing(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.is_started_by(user.id)
            || user
                .has_permission(workflow.tenant_id, PermissionName::RetrySigning)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(
            "Only the workflow's creator, or someone allowed to retry signed copies, can make it.",
        ))
    }

    /// The creator and signatories may see a workflow's approvals; so may anyone holding
    /// `workflows.view_any` in its tenant.
    pub async fn view(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.involves(user.id).await?
            || user
                .has_permission(workflow.tenant_id, PermissionName::ViewAnyWorkflow)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(
            "Only the workflow's creator and signatories, or someone allowed to see every workflow, can see its approvals.",
        ))
    }
}

/// Whether the user is a signatory in any of the workflows.
pub(crate) async fn signs_in_any(workflow_ids: &[uuid::Uuid], user_id: uuid::Uuid) -> laravel::Result<bool> {
    let level_ids = DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::user_id.eq(user_id) & DocumentWorkflowParticipant::deleted_at.is_null())
        .pluck(DocumentWorkflowParticipant::document_workflow_level_id)
        .await?;

    DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::id.is_in(&level_ids)
                & DocumentWorkflowLevel::document_workflow_id.is_in(workflow_ids)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .exists()
        .await
}

#[versioned]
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
            name: "Approval",
            r#type: WorkflowType::ElectronicSignature,
            status: WorkflowStatus::Draft,
            max_level: 1i16,
            recall_policy: RecallPolicy::Owner,
        })
    }

    pub fn started(self) -> Self {
        self.state(|workflow, _| {
            workflow
                .status(WorkflowStatus::Pending)
                .current_level(Some(1i16))
                .started_at(Some(laravel::now()))
        })
    }
}
