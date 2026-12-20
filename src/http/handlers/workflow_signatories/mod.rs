//! Changing who signs a running workflow, as someone holding
//! `workflows.ongoing.change_signatories`: removing a signatory who hasn't decided, with a reason,
//! and adding a member to a level that hasn't finished. Decisions already made never change.
//!
//! Like decisions, recalls and cancelling, each change locks the workflow row first, so it can't
//! cross a signatory's decision. A removed participation is soft-deleted and its boxes dropped;
//! someone added again gets a fresh one. Someone added has no boxes until they're placed
//! (`workflows/fields_update_action.rs`), and can't approve before.

pub mod destroy_action;
pub mod store_action;

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::StatusCode;
use laravel::model::create;
use serde_json::json;

use crate::http::handlers::workflows::{approvals_page, review_page};
use crate::models::{
    DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, DocumentWorkflowReminder, NotificationType, ParticipantStatus, TenantUser, User,
    WorkflowAction, WorkflowLevelStatus,
};
use crate::notifications::{Notification, notify};

/// Adds `user_id` to level `level` of the workflow. Someone joining the active level is asked to
/// sign straight away; someone in a later level is told they were added.
pub async fn add(workflow_id: uuid::Uuid, actor: &User, level: i16, user_id: uuid::Uuid) -> laravel::Result<()> {
    db::transaction(async |_| Box::pin(add_in_transaction(workflow_id, actor, level, user_id)).await).await
}

async fn add_in_transaction(
    workflow_id: uuid::Uuid,
    actor: &User,
    number: i16,
    user_id: uuid::Uuid,
) -> laravel::Result<()> {
    let workflow = locked(workflow_id).await?;

    let level = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::level.eq(number)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .first()
        .await?
        .ok_or_else(|| {
            laravel::abort_with(
                StatusCode::UNPROCESSABLE_ENTITY,
                crate::tr!("workflows.thisWorkflowHasNo"),
            )
        })?;
    level.ensure_can_join()?;

    // Otherwise whoever may change signatories could put themselves in place of those the creator
    // chose, and sign the workflow through alone.
    if user_id == actor.id {
        laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("workflows.youCantAddYourself"));
    }
    if !TenantUser::is_member(workflow.tenant_id, user_id).await? {
        laravel::abort!(
            StatusCode::UNPROCESSABLE_ENTITY,
            crate::tr!("workflows.chooseAMemberOf")
        );
    }
    let user = User::find_or_fail(user_id).await?;
    if signs_in(&workflow, user.id).await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            crate::tr!("workflows.alreadySignsInThis", name = user.name)
        );
    }

    let participant = create!(DocumentWorkflowParticipant {
        document_workflow_level_id: level.id,
        tenant_id: workflow.tenant_id,
        user_id: user.id,
    })
    .await?;
    // Joining the active level, they get the level's full SLA from now.
    if level.status == WorkflowLevelStatus::Active {
        DocumentWorkflowReminder::schedule(&workflow, &level, &[participant.id]).await?;
    }

    DocumentWorkflowAuditLog::record(
        &workflow,
        actor,
        "signatory.added",
        Some(json!({ "signatory": { "name": user.name, "email": user.email }, "level": level.level })),
    )
    .await?;

    let level_name = level.display_name();
    let told = if level.status == WorkflowLevelStatus::Active {
        Notification {
            r#type: NotificationType::SignatureRequested,
            title: crate::text!("notifications.yourSignatureIsNeeded"),
            body: crate::text!(
                "notifications.addedYouToYou",
                actor = actor.name,
                workflow = workflow.name,
                levelName = level_name
            ),
            path: Some(review_page::path(&workflow)),
        }
    } else {
        Notification {
            r#type: NotificationType::SignatoriesChanged,
            title: crate::text!("notifications.youWereAddedAs"),
            body: crate::text!(
                "notifications.addedYouToYoull",
                actor = actor.name,
                workflow = workflow.name,
                levelName = level_name
            ),
            path: Some(review_page::path(&workflow)),
        }
    };
    notify(workflow.tenant_id, &[user.id], told).await?;

    tell_creator(
        &workflow,
        actor,
        &[user.id],
        crate::text!(
            "notifications.addedThemCreator",
            actor = actor.name,
            user = user.name,
            workflow = workflow.name,
            levelName = level_name
        ),
    )
    .await
}

/// Puts `user_id` in the place of a signatory who hasn't decided, in the same level: they're
/// added, and the signatory removed with `reason`, at once. Each is told, as for adding and
/// removing.
pub async fn replace(
    workflow_id: uuid::Uuid,
    actor: &User,
    participant_id: uuid::Uuid,
    user_id: uuid::Uuid,
    reason: String,
) -> laravel::Result<()> {
    // Checked below against the workflow, which the route already checked is this organization's.
    let participant = DocumentWorkflowParticipant::unscoped()
        .filter(DocumentWorkflowParticipant::id.eq(participant_id))
        .with(DocumentWorkflowParticipant::document_workflow_level)
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    // Another workflow's signatory is as good as missing, before anyone is added in their place.
    if participant.document_workflow_level.document_workflow_id != workflow_id {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    let level = participant.document_workflow_level.level;

    db::transaction(async |_| {
        Box::pin(add_in_transaction(workflow_id, actor, level, user_id)).await?;
        Box::pin(remove_in_transaction(
            workflow_id,
            actor,
            participant_id,
            reason.clone(),
        ))
        .await
    })
    .await
}

/// Removes a signatory who hasn't decided, with a reason they're told. Someone else in their
/// level must still be waiting: a level is never finished by removing people, only by approvals,
/// so the last one waiting is replaced instead.
pub async fn remove(
    workflow_id: uuid::Uuid,
    actor: &User,
    participant_id: uuid::Uuid,
    reason: String,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        Box::pin(remove_in_transaction(
            workflow_id,
            actor,
            participant_id,
            reason.clone(),
        ))
        .await
    })
    .await
}

async fn remove_in_transaction(
    workflow_id: uuid::Uuid,
    actor: &User,
    participant_id: uuid::Uuid,
    reason: String,
) -> laravel::Result<()> {
    let workflow = locked(workflow_id).await?;

    let participant = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(DocumentWorkflowParticipant::id.eq(participant_id) & DocumentWorkflowParticipant::deleted_at.is_null())
        .with(DocumentWorkflowParticipant::user)
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let level = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::id.eq(participant.document_workflow_level_id)
                & DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let user = &participant.user;

    workflow.ensure_can_remove(&level, &participant).await?;

    // They never signed, so their boxes hold nothing to keep.
    DocumentWorkflowField::scoped(workflow.tenant_id)
        .filter(DocumentWorkflowField::document_workflow_participant_id.eq(participant.id))
        .delete()
        .await?;
    let updated = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::id.eq(participant.id)
                & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .update()
        .deleted_at(Some(laravel::now()))
        .deleted_by_user_id(Some(actor.id))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;
    DocumentWorkflowReminder::cancel_for_participant(workflow.tenant_id, participant.id).await?;

    DocumentWorkflowAuditLog::record(
        &workflow,
        actor,
        "signatory.removed",
        Some(json!({
            "signatory": { "name": user.name, "email": user.email },
            "level": level.level,
            "reason": reason,
        })),
    )
    .await?;

    notify(
        workflow.tenant_id,
        &[user.id],
        Notification {
            r#type: NotificationType::SignatoriesChanged,
            title: crate::text!("notifications.youWereRemovedAs"),
            body: crate::text!(
                "notifications.removedYouFromSo",
                actor = actor.name,
                workflow = workflow.name,
                reason = reason
            ),
            path: None,
        },
    )
    .await?;
    tell_creator(
        &workflow,
        actor,
        &[user.id],
        crate::text!(
            "notifications.removedThemCreator",
            actor = actor.name,
            user = user.name,
            workflow = workflow.name,
            levelName = level.display_name(),
            reason = reason
        ),
    )
    .await
}

async fn locked(workflow_id: uuid::Uuid) -> laravel::Result<DocumentWorkflow> {
    // Re-read under a lock; the id is of a workflow the route already checked is this organization's.
    let workflow = DocumentWorkflow::unscoped()
        .filter(DocumentWorkflow::id.eq(workflow_id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    workflow.ensure_allows(WorkflowAction::ChangeSignatories)?;

    Ok(workflow)
}

/// Whether `user_id` has a place in the workflow, at any level, decided or not.
async fn signs_in(workflow: &DocumentWorkflow, user_id: uuid::Uuid) -> laravel::Result<bool> {
    let level_ids = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::user_id.eq(user_id)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .exists()
        .await
}

/// Tells the workflow's creator about a change someone else made, unless they're among `told`.
async fn tell_creator(
    workflow: &DocumentWorkflow,
    actor: &User,
    told: &[uuid::Uuid],
    body: crate::i18n::Text,
) -> laravel::Result<()> {
    let creator = workflow.created_by_user_id;
    if creator == actor.id || told.contains(&creator) {
        return Ok(());
    }

    notify(
        workflow.tenant_id,
        &[creator],
        Notification {
            r#type: NotificationType::SignatoriesChanged,
            title: crate::text!("notifications.signatoriesChanged2"),
            body,
            path: Some(approvals_page::path(workflow)),
        },
    )
    .await
}
