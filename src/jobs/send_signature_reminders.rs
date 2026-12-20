use laravel::db;
use laravel::queue::{Queueable, job};

use crate::http::handlers::workflows::review_page;
use laravel::model::create;
use serde_json::json;

use crate::models::{
    AuditActorType, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowReminder, NotificationType, ParticipantStatus, User, WorkflowLevelStatus, WorkflowStatus,
};
use crate::notifications::{Notification, notify};

/// Reminders looked at per run; the rest wait for the next one.
const BATCH: u64 = 200;

/// Sends the signature reminders that are due, half-way through a level's SLA, to signatories
/// still to decide. Each is checked again first: one whose signatory decided or was removed, or
/// whose workflow ended, is cancelled instead; one whose workflow waits on a recall waits too.
/// Each reminder sent, and each deadline that passes while it stands, goes in the workflow's
/// history, and so in its signed copy's audit trail.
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

        // Every organization's standing deadlines that have passed and aren't recorded yet.
        let passed = DocumentWorkflowReminder::unscoped()
            .filter(
                DocumentWorkflowReminder::deadline_at.le(laravel::now())
                    & DocumentWorkflowReminder::deadline_passed_at.is_null()
                    & DocumentWorkflowReminder::cancelled_at.is_null(),
            )
            .order_by(DocumentWorkflowReminder::deadline_at.asc())
            .limit(BATCH)
            .get()
            .await?;
        for reminder in passed {
            let reminder_id = reminder.id;
            if let Err(error) = db::transaction(async |_| record_passed(&reminder).await).await {
                tracing::warn!(%reminder_id, %error, "Couldn't record a passed deadline");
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

    record(&workflow, "reminder.sent", reminder, &participant, &level).await?;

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

/// Records in the workflow's history that the reminder's deadline passed with its signatory
/// still to decide, once. A workflow waiting on a recall is looked at again once it carries on.
async fn record_passed(reminder: &DocumentWorkflowReminder) -> laravel::Result<()> {
    let tenant_id = reminder.tenant_id;
    let workflow = DocumentWorkflow::scoped(tenant_id)
        .find_or_fail(reminder.document_workflow_id)
        .await?;
    if workflow.status != WorkflowStatus::Pending || workflow.deleted_at.is_some() {
        return Ok(());
    }
    // Claimed first, so another run doesn't record it too.
    let claimed = DocumentWorkflowReminder::scoped(tenant_id)
        .filter(DocumentWorkflowReminder::id.eq(reminder.id) & DocumentWorkflowReminder::deadline_passed_at.is_null())
        .update()
        .deadline_passed_at(Some(laravel::now()))
        .await?;
    if claimed == 0 {
        return Ok(());
    }

    let participant = DocumentWorkflowParticipant::scoped(tenant_id)
        .find_or_fail(reminder.document_workflow_participant_id)
        .await?;
    let level = DocumentWorkflowLevel::scoped(tenant_id)
        .find_or_fail(participant.document_workflow_level_id)
        .await?;

    record(&workflow, "deadline.passed", reminder, &participant, &level).await
}

/// A history entry by Paperless itself about the reminder's signatory: who, in which level, and
/// their deadline.
async fn record(
    workflow: &DocumentWorkflow,
    action: &str,
    reminder: &DocumentWorkflowReminder,
    participant: &DocumentWorkflowParticipant,
    level: &DocumentWorkflowLevel,
) -> laravel::Result<()> {
    let signatory = User::find_or_fail(participant.user_id).await?;
    create!(DocumentWorkflowAuditLog {
        document_workflow_id: workflow.id,
        tenant_id: workflow.tenant_id,
        actor_type: AuditActorType::System,
        action: action,
        subject_type: Some("document_workflow_participant"),
        subject_id: Some(participant.id),
        metadata: Some(json!({
            "signatory": { "name": signatory.name, "email": signatory.email },
            "level": level.level,
            "deadline_at": reminder.deadline_at.to_string(),
        })),
    })
    .await?;

    Ok(())
}
