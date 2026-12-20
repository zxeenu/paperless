use laravel::db;
use laravel::queue::{Queueable, job};

use crate::http::handlers::workflows::review_page;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowReminder, NotificationType,
    ParticipantStatus, WorkflowLevelStatus, WorkflowStatus,
};
use crate::notifications::{Notification, notify};

/// Reminders looked at per run; the rest wait for the next one.
const BATCH: u64 = 200;

/// Sends the signature reminders that are due, half-way through a level's SLA, to signatories
/// still to decide. Each is checked again first: one whose signatory decided or was removed, or
/// whose workflow ended, is cancelled instead; one whose workflow waits on a recall waits too.
#[derive(Queueable)]
pub struct SendSignatureReminders;

#[job]
impl SendSignatureReminders {
    pub async fn handle(self) -> laravel::Result<()> {
        // Due reminders in every organization; each is checked against its own workflow below.
        let due = DocumentWorkflowReminder::unscoped()
            .filter(
                DocumentWorkflowReminder::due_at.le(laravel::now())
                    & DocumentWorkflowReminder::sent_at.is_null()
                    & DocumentWorkflowReminder::cancelled_at.is_null(),
            )
            .order_by(DocumentWorkflowReminder::due_at.asc())
            .limit(BATCH)
            .get()
            .await?;

        // One reminder going wrong mustn't hold up the others; it's tried again next run.
        for reminder in due {
            let reminder_id = reminder.id;
            if let Err(error) = db::transaction(async |_| send(&reminder).await).await {
                tracing::warn!(%reminder_id, %error, "Couldn't send a signature reminder");
            }
        }

        Ok(())
    }
}

async fn send(reminder: &DocumentWorkflowReminder) -> laravel::Result<()> {
    let tenant_id = reminder.tenant_id;
    let workflow = DocumentWorkflow::scoped(tenant_id)
        .find_or_fail(reminder.document_workflow_id)
        .await?;
    if workflow.status == WorkflowStatus::RecallPending {
        return Ok(());
    }
    let participant = DocumentWorkflowParticipant::scoped(tenant_id)
        .find_or_fail(reminder.document_workflow_participant_id)
        .await?;
    let level = DocumentWorkflowLevel::scoped(tenant_id)
        .find_or_fail(participant.document_workflow_level_id)
        .await?;

    let still_needed = workflow.status == WorkflowStatus::Pending
        && workflow.deleted_at.is_none()
        && level.status == WorkflowLevelStatus::Active
        && participant.status == ParticipantStatus::Pending
        && participant.deleted_at.is_none();

    let open = || {
        DocumentWorkflowReminder::scoped(tenant_id).filter(
            DocumentWorkflowReminder::id.eq(reminder.id)
                & DocumentWorkflowReminder::sent_at.is_null()
                & DocumentWorkflowReminder::cancelled_at.is_null(),
        )
    };
    if !still_needed {
        open().update().cancelled_at(Some(laravel::now())).await?;
        return Ok(());
    }
    // Claimed first, so a reminder another run already sent isn't sent twice.
    if open().update().sent_at(Some(laravel::now())).await? == 0 {
        return Ok(());
    }

    let days = level.sla_days.unwrap_or_default();
    notify(
        tenant_id,
        &[participant.user_id],
        Notification {
            r#type: NotificationType::SignatureReminder,
            title: crate::text!("notifications.yourSignatureIsStill"),
            body: if days == 1 {
                crate::text!(
                    "notifications.stillWaitingOneDay",
                    workflow = workflow.name,
                    levelName = level.display_name()
                )
            } else {
                crate::text!(
                    "notifications.stillWaitingDays",
                    workflow = workflow.name,
                    levelName = level.display_name(),
                    days = days
                )
            },
            path: Some(review_page::path(&workflow)),
        },
    )
    .await
}
