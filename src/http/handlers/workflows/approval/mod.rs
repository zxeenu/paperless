//! Deciding on a workflow. The steps every workflow type shares live here; what a type needs
//! from a signatory before they can approve, and what they review, live in that type's module.

pub mod electronic_signature;

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::StatusCode;
use laravel::model::{Relation as _, create};
use serde_json::json;

use crate::events::workflows::WorkflowApproved;
use crate::http::handlers::workflows::{approvals_page, review_page};
use crate::models::TenantOwned;
use crate::models::{
    AuditActorType, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowReminder, IdentityConfirmation, NotificationType, ParticipantStatus, User, UserAlias,
    WorkflowLevelStatus, WorkflowStatus, WorkflowType,
};
use crate::notifications::{Notification, notify};

#[derive(Clone)]
pub enum Decision {
    Approve,
    Reject { reason: String },
}

/// A decision, how the signatory confirmed it was them when they made it, if they did, and
/// what they typed into their text boxes, by box, to approve.
#[derive(Clone)]
pub struct Decided {
    pub decision: Decision,
    pub confirmed_with: Option<IdentityConfirmation>,
    pub texts: Vec<(uuid::Uuid, String)>,
}

impl From<Decision> for Decided {
    fn from(decision: Decision) -> Self {
        Self {
            decision,
            confirmed_with: None,
            texts: Vec::new(),
        }
    }
}

/// Records the actor's decision in the workflow's active level, then moves the workflow on: to the
/// next level once everyone in this one has approved, to approved after the last level, or to
/// rejected as soon as anyone rejects, which skips the levels after it.
pub async fn decide(
    workflow_id: uuid::Uuid,
    actor: &User,
    decided: impl Into<Decided>,
) -> laravel::Result<DocumentWorkflow> {
    let decided = decided.into();
    // Boxed: the body's state is large enough to overflow a thread's stack in debug builds.
    let workflow =
        db::transaction(async |_| Box::pin(decide_in_transaction(workflow_id, actor, decided.clone())).await).await?;

    made_progress(&workflow).await;

    Ok(workflow)
}

/// After the commit that moved `workflow` on: once it's approved, makes the signed copy. Run
/// after the commit so the queued listener sees the approval. The approval stands even if the
/// signed copy can't be made now; `signing::sign` can make it later.
pub async fn made_progress(workflow: &DocumentWorkflow) {
    if workflow.status == WorkflowStatus::Approved
        && let Err(error) = (WorkflowApproved {
            workflow_id: workflow.id,
        })
        .dispatch()
        .await
    {
        tracing::error!(%error, workflow_id = %workflow.id, "Failed to make the signed copy");
    }
}

async fn decide_in_transaction(
    workflow_id: uuid::Uuid,
    actor: &User,
    decided: Decided,
) -> laravel::Result<DocumentWorkflow> {
    // Locked, so two signatories finishing a level at once can't both advance it.
    // Re-read under a lock; the id is of a workflow the route already checked is this organization's.
    let workflow = DocumentWorkflow::unscoped()
        .filter(DocumentWorkflow::id.eq(workflow_id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    let participation = workflow.active_participation(actor.id).await?;
    workflow.ensure_can_decide(participation.as_ref().map(|(level, participant)| (level, participant)))?;
    let (level, participant) = participation.expect("ensure_can_decide refuses without one");

    // Each step is boxed so no single future grows large enough to overflow the stack.
    let confirmed_with = decided.confirmed_with;
    match decided.decision {
        Decision::Approve => {
            Box::pin(approve(
                &workflow,
                &level,
                &participant,
                actor,
                confirmed_with,
                &decided.texts,
            ))
            .await?
        }
        Decision::Reject { reason } => Box::pin(reject(&workflow, &participant, actor, reason, confirmed_with)).await?,
    }

    DocumentWorkflow::scoped(workflow.tenant_id)
        .find_or_fail(workflow.id)
        .await
}

async fn approve(
    workflow: &DocumentWorkflow,
    level: &DocumentWorkflowLevel,
    participant: &DocumentWorkflowParticipant,
    actor: &User,
    confirmed_with: Option<IdentityConfirmation>,
    texts: &[(uuid::Uuid, String)],
) -> laravel::Result<()> {
    let typed = match workflow.r#type {
        WorkflowType::ElectronicSignature => electronic_signature::approve(workflow, participant, texts).await?,
    };

    let updated = DocumentWorkflowParticipant::scoped(participant.tenant_id)
        .filter(
            DocumentWorkflowParticipant::id.eq(participant.id)
                & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending),
        )
        .update()
        .status(ParticipantStatus::Approved)
        .decision_at(Some(laravel::now()))
        .decided_name(Some(actor.name.clone()))
        .decided_email(Some(actor.email.clone()))
        .decided_aliases(UserAlias::recorded(actor.id, &workflow.name_languages().await?).await?)
        .identity_confirmed_with(confirmed_with)
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;
    DocumentWorkflowReminder::cancel_for_participant(workflow.tenant_id, participant.id).await?;

    audit(
        workflow,
        actor,
        "participant.approved",
        "document_workflow_participant",
        participant.id,
        Some(json!({ "identity_confirmed_with": confirmed_with, "typed": typed })),
    )
    .await?;

    Box::pin(advance(workflow, level, actor)).await
}

/// Moves the workflow on once nobody in `level`, its active level, is still to decide: to the
/// next level, or to approved after the last. Run under the workflow's row lock, after a
/// signatory approved or one still to decide was removed. Nothing happens while anyone's waiting.
pub async fn advance(workflow: &DocumentWorkflow, level: &DocumentWorkflowLevel, actor: &User) -> laravel::Result<()> {
    let still_waiting = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.eq(level.id)
                & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .exists()
        .await?;

    if still_waiting {
        return Ok(());
    }

    let updated = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(DocumentWorkflowLevel::id.eq(level.id) & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Active))
        .update()
        .status(WorkflowLevelStatus::Approved)
        .completed_at(Some(laravel::now()))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    // Checked below, so a wrong level fails loudly.
    let next_level = DocumentWorkflowLevel::unscoped()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::level.gt(level.level)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .first()
        .await?;

    if let Some(next_level) = &next_level {
        next_level.ensure_belongs_to(workflow.tenant_id)?;
    }
    match next_level {
        Some(next_level) => Box::pin(activate(workflow, next_level, actor)).await,
        None => Box::pin(complete(workflow, actor)).await,
    }
}

async fn activate(workflow: &DocumentWorkflow, mut level: DocumentWorkflowLevel, actor: &User) -> laravel::Result<()> {
    let updated = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(DocumentWorkflowLevel::id.eq(level.id) & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Pending))
        .update()
        .status(WorkflowLevelStatus::Active)
        .activated_at(Some(laravel::now()))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    let updated = workflow.versioned_update().current_level(Some(level.level)).await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    audit(
        workflow,
        actor,
        "level.activated",
        "document_workflow_level",
        level.id,
        Some(json!({ "level": level.level })),
    )
    .await?;

    level
        .load(
            DocumentWorkflowLevel::participants
                .query(|participants| participants.filter(DocumentWorkflowParticipant::deleted_at.is_null())),
        )
        .await?;

    let level_name = level.name.clone().unwrap_or_else(|| format!("Level {}", level.level));

    let mut signatories = Vec::with_capacity(level.participants.len());
    for participant in &level.participants {
        participant.ensure_belongs_to(workflow.tenant_id)?;
        signatories.push(participant.user_id);
    }
    let participant_ids: Vec<_> = level.participants.iter().map(|participant| participant.id).collect();
    DocumentWorkflowReminder::schedule(workflow, &level, &participant_ids).await?;
    notify(
        workflow.tenant_id,
        &signatories,
        Notification {
            r#type: NotificationType::SignatureRequested,
            title: crate::text!("notifications.yourSignatureIsNeeded"),
            body: crate::text!(
                "notifications.isReadyForYour",
                workflow = workflow.name,
                levelName = level_name
            ),
            path: Some(review_page::path(workflow)),
        },
    )
    .await
}

async fn complete(workflow: &DocumentWorkflow, actor: &User) -> laravel::Result<()> {
    let updated = workflow
        .versioned_update()
        .status(WorkflowStatus::Approved)
        .current_level(None::<i16>)
        .completed_at(Some(laravel::now()))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    audit(
        workflow,
        actor,
        "workflow.approved",
        "document_workflow",
        workflow.id,
        None,
    )
    .await?;

    notify(
        workflow.tenant_id,
        &[workflow.created_by_user_id],
        Notification {
            r#type: NotificationType::WorkflowApproved,
            title: crate::text!("notifications.workflowApproved2"),
            body: crate::text!("notifications.everyoneApproved2", workflow = workflow.name),
            path: Some(approvals_page::path(workflow)),
        },
    )
    .await
}

async fn reject(
    workflow: &DocumentWorkflow,
    participant: &DocumentWorkflowParticipant,
    actor: &User,
    reason: String,
    confirmed_with: Option<IdentityConfirmation>,
) -> laravel::Result<()> {
    let now = laravel::now();

    let updated = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::id.eq(participant.id)
                & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending),
        )
        .update()
        .status(ParticipantStatus::Rejected)
        .decision_at(Some(now.clone()))
        .decided_name(Some(actor.name.clone()))
        .decided_email(Some(actor.email.clone()))
        .decided_aliases(UserAlias::recorded(actor.id, &workflow.name_languages().await?).await?)
        .rejection_reason(Some(reason.clone()))
        .identity_confirmed_with(confirmed_with)
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::level.gt(workflow.current_level.unwrap_or_default())
                & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Pending)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .update()
        .status(WorkflowLevelStatus::Skipped)
        .await?;

    DocumentWorkflowReminder::cancel_for_workflow(workflow).await?;

    // The level where it stopped stays current, so it's clear who rejected it.
    let updated = workflow
        .versioned_update()
        .status(WorkflowStatus::Rejected)
        .completed_at(Some(now))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    audit(
        workflow,
        actor,
        "participant.rejected",
        "document_workflow_participant",
        participant.id,
        Some(json!({ "reason": reason, "identity_confirmed_with": confirmed_with })),
    )
    .await?;

    notify(
        workflow.tenant_id,
        &[workflow.created_by_user_id],
        Notification {
            r#type: NotificationType::WorkflowRejected,
            title: crate::text!("notifications.workflowRejected2"),
            body: crate::text!(
                "notifications.rejected2",
                actor = actor.name,
                workflow = workflow.name,
                reason = reason
            ),
            path: Some(approvals_page::path(workflow)),
        },
    )
    .await
}

async fn audit(
    workflow: &DocumentWorkflow,
    actor: &User,
    action: &str,
    subject_type: &str,
    subject_id: uuid::Uuid,
    metadata: Option<serde_json::Value>,
) -> laravel::Result<()> {
    create!(DocumentWorkflowAuditLog {
        document_workflow_id: workflow.id,
        tenant_id: workflow.tenant_id,
        actor_type: AuditActorType::User,
        user_id: Some(actor.id),
        action: action,
        subject_type: Some(subject_type),
        subject_id: Some(subject_id),
        metadata: metadata,
    })
    .await?;

    Ok(())
}
