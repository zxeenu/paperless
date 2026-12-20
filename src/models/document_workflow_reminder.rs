use std::collections::HashMap;

use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, WorkflowStatus};

/// A reminder to a signatory who hasn't decided, due half-way through their level's SLA,
/// counted from when the level activated or from when they were added to it.
/// `SendSignatureReminders` sends it, unless it's cancelled first. It also carries the
/// signatory's deadline, which stands until it's cancelled, sent or not.
#[tenant_owned]
#[model]
pub struct DocumentWorkflowReminder {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,
    pub document_workflow_participant_id: uuid::Uuid,

    pub due_at: Timestamp,
    /// When the SLA runs out for this signatory.
    pub deadline_at: Timestamp,
    pub sent_at: Option<Timestamp>,
    /// When it stopped applying: its signatory decided or was removed, or the workflow ended.
    /// Unsent, it never goes out; sent or not, its deadline no longer stands.
    pub cancelled_at: Option<Timestamp>,
    /// When the workflow's history recorded the deadline passing while it still stood.
    pub deadline_passed_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub document_workflow_participant: BelongsTo<DocumentWorkflowParticipant>,
}

impl DocumentWorkflowReminder {
    /// Schedules a reminder for each of `participants` in `level`, which has just activated or
    /// which they've just joined: due after half its SLA. Nothing when the level has no SLA.
    pub async fn schedule(
        workflow: &DocumentWorkflow,
        level: &DocumentWorkflowLevel,
        participants: &[uuid::Uuid],
    ) -> laravel::Result<()> {
        let Some(days) = level.sla_days.filter(|days| *days > 0) else {
            return Ok(());
        };
        let now = laravel::now();
        let hours = i64::from(days) * 24;

        for &participant_id in participants {
            create!(DocumentWorkflowReminder {
                tenant_id: workflow.tenant_id,
                document_workflow_id: workflow.id,
                document_workflow_participant_id: participant_id,
                due_at: now.plus((hours / 2).hours()),
                deadline_at: now.plus(hours.hours()),
            })
            .await?;
        }

        Ok(())
    }

    /// Cancels the participant's reminder: they decided or were removed.
    pub async fn cancel_for_participant(tenant_id: uuid::Uuid, participant_id: uuid::Uuid) -> laravel::Result<()> {
        Self::scoped(tenant_id)
            .filter(Self::document_workflow_participant_id.eq(participant_id) & Self::cancelled_at.is_null())
            .update()
            .cancelled_at(Some(laravel::now()))
            .await?;

        Ok(())
    }

    /// Cancels every reminder of the workflow: it was rejected, recalled or cancelled.
    pub async fn cancel_for_workflow(workflow: &DocumentWorkflow) -> laravel::Result<()> {
        Self::scoped(workflow.tenant_id)
            .filter(Self::document_workflow_id.eq(workflow.id) & Self::cancelled_at.is_null())
            .update()
            .cancelled_at(Some(laravel::now()))
            .await?;

        Ok(())
    }

    /// The deadline that stands for each of `participants` who has one.
    pub async fn deadlines_of(
        tenant_id: uuid::Uuid,
        participants: &[uuid::Uuid],
    ) -> laravel::Result<HashMap<uuid::Uuid, Timestamp>> {
        if participants.is_empty() {
            return Ok(HashMap::new());
        }

        Ok(Self::scoped(tenant_id)
            .filter(Self::document_workflow_participant_id.is_in(participants) & Self::cancelled_at.is_null())
            .get()
            .await?
            .into_iter()
            .map(|reminder| (reminder.document_workflow_participant_id, reminder.deadline_at))
            .collect())
    }

    /// The workflows with a deadline that has run out and still stands. Only running workflows
    /// count as overdue: a recall pauses one without ending its deadlines.
    pub async fn overdue_workflow_ids(tenant_id: uuid::Uuid) -> laravel::Result<Vec<uuid::Uuid>> {
        let workflow_ids = Self::scoped(tenant_id)
            .filter(Self::deadline_at.lt(laravel::now()) & Self::cancelled_at.is_null())
            .pluck(Self::document_workflow_id)
            .await?;

        DocumentWorkflow::scoped(tenant_id)
            .filter(
                DocumentWorkflow::id.is_in(&workflow_ids)
                    & DocumentWorkflow::status.eq(WorkflowStatus::Pending)
                    & DocumentWorkflow::deleted_at.is_null(),
            )
            .pluck(DocumentWorkflow::id)
            .await
    }
}
