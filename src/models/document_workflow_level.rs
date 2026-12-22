use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{DocumentWorkflow, DocumentWorkflowParticipant, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowLevelStatus {
    Pending,
    Active,
    Approved,
    Skipped,
}

#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowLevel {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,

    pub level: i16,
    pub name: Option<String>,
    #[default]
    pub status: WorkflowLevelStatus,
    /// Days its signatories have to decide once it's active; `None` for no limit. Half-way
    /// through, those still to decide are reminded.
    pub sla_days: Option<i16>,

    pub activated_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub deleted_by_user: BelongsTo<Option<User>>,

    #[has_many]
    pub participants: HasMany<DocumentWorkflowParticipant>,
}

impl DocumentWorkflowLevel {
    /// Its name, or "Level N" when it has none.
    pub fn display_name(&self) -> String {
        self.name.clone().unwrap_or_else(|| format!("Level {}", self.level))
    }

    /// Whether signatories can still join it or be removed from it: it hasn't finished.
    pub fn is_open(&self) -> bool {
        matches!(self.status, WorkflowLevelStatus::Pending | WorkflowLevelStatus::Active)
    }

    /// Marks the levels after the workflow's current one that never started as skipped, when it
    /// ends early. A pending recall request leaves `current_level` alone, so it's where the
    /// workflow stopped either way.
    pub async fn skip_after_current(workflow: &DocumentWorkflow) -> laravel::Result<()> {
        Self::scoped(workflow.tenant_id)
            .filter(
                Self::document_workflow_id.eq(workflow.id)
                    & Self::level.gt(workflow.current_level.unwrap_or_default())
                    & Self::status.eq(WorkflowLevelStatus::Pending)
                    & Self::deleted_at.is_null(),
            )
            .update()
            .status(WorkflowLevelStatus::Skipped)
            .await?;

        Ok(())
    }

    /// Refuses with `409` once it has finished, so nobody can join it.
    pub fn ensure_can_join(&self) -> laravel::Result<()> {
        if !self.is_open() {
            laravel::abort!(StatusCode::CONFLICT, crate::tr!("workflows.thatLevelHasFinished"));
        }

        Ok(())
    }
}

impl Hooks for DocumentWorkflowLevel {
    async fn creating(level: &mut Draft<Self>) -> laravel::Result<()> {
        if level.get(DocumentWorkflowLevel::tenant_id).is_none()
            && let Some(&parent_id) = level.get(DocumentWorkflowLevel::document_workflow_id)
        {
            // A level takes its organization from its workflow, so this is how it learns it.
            let tenant_id = DocumentWorkflow::unscoped().find_or_fail(parent_id).await?.tenant_id;
            level.set(DocumentWorkflowLevel::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(DocumentWorkflowLevel)]
pub struct DocumentWorkflowLevelFactory;

impl DocumentWorkflowLevelFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowLevel> {
        create!(DocumentWorkflowLevel {
            document_workflow: DocumentWorkflow::factory(),
            level: 1i16,
        })
    }

    pub fn level(self, level: i16) -> Self {
        self.state(move |workflow_level, _| workflow_level.level(level))
    }

    pub fn active(self) -> Self {
        self.state(|workflow_level, _| {
            workflow_level
                .status(WorkflowLevelStatus::Active)
                .activated_at(Some(laravel::now()))
        })
    }
}
