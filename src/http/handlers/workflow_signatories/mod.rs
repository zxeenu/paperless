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

use super::workflows::approval::{advance, made_progress};
use crate::models::{
    DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, NotificationType, ParticipantStatus, TenantUser, User, WorkflowAction,
    WorkflowLevelStatus,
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

    let level = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::level.eq(number)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(StatusCode::UNPROCESSABLE_ENTITY, "This workflow has no such level."))?;
    if !matches!(level.status, WorkflowLevelStatus::Pending | WorkflowLevelStatus::Active) {
        laravel::abort!(StatusCode::CONFLICT, "That level has finished, so nobody can join it.");
    }

    if !TenantUser::is_member(workflow.tenant_id, user_id).await? {
        laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, "Choose a member of the organization.");
    }
    let user = User::find_or_fail(user_id).await?;
    if signs_in(&workflow, user.id).await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            format!("{} already signs in this workflow.", user.name)
        );
    }

    create!(DocumentWorkflowParticipant {
        document_workflow_level_id: level.id,
        tenant_id: workflow.tenant_id,
        user_id: user.id,
    })
    .await?;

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
            title: "Your signature is needed".to_string(),
            body: format!(
                "{} added you to “{}” ({level_name}). You can sign once your signature boxes are placed.",
                actor.name, workflow.name
            ),
            path: Some(format!("/workflows/{}/review", workflow.id)),
        }
    } else {
        Notification {
            r#type: NotificationType::SignatoriesChanged,
            title: "You were added as a signatory".to_string(),
            body: format!(
                "{} added you to “{}” ({level_name}). You'll be told when it's your turn.",
                actor.name, workflow.name
            ),
            path: Some(format!("/workflows/{}/review", workflow.id)),
        }
    };
    notify(workflow.tenant_id, &[user.id], told).await?;

    tell_creator(
        &workflow,
        actor,
        &[user.id],
        format!(
            "{} added {} to “{}” ({level_name}). They can sign once you or whoever added them places their signature boxes.",
            actor.name, user.name, workflow.name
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
    let participant = DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::id.eq(participant_id))
        .with(DocumentWorkflowParticipant::document_workflow_level)
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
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
    .map(|_| ())
}

/// Removes a signatory who hasn't decided, with a reason they're told. When everyone else in
/// the active level has approved, the workflow moves on as if they had.
pub async fn remove(
    workflow_id: uuid::Uuid,
    actor: &User,
    participant_id: uuid::Uuid,
    reason: String,
) -> laravel::Result<()> {
    let workflow = db::transaction(async |_| {
        Box::pin(remove_in_transaction(
            workflow_id,
            actor,
            participant_id,
            reason.clone(),
        ))
        .await
    })
    .await?;

    made_progress(&workflow).await;

    Ok(())
}

async fn remove_in_transaction(
    workflow_id: uuid::Uuid,
    actor: &User,
    participant_id: uuid::Uuid,
    reason: String,
) -> laravel::Result<DocumentWorkflow> {
    let workflow = locked(workflow_id).await?;

    let participant = DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::id.eq(participant_id) & DocumentWorkflowParticipant::deleted_at.is_null())
        .with(DocumentWorkflowParticipant::user)
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let level = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::id.eq(participant.document_workflow_level_id)
                & DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let user = &participant.user;

    if participant.status != ParticipantStatus::Pending {
        laravel::abort!(
            StatusCode::CONFLICT,
            format!("{} already decided, so they stay in the workflow.", user.name)
        );
    }
    let others = DocumentWorkflowParticipant::query()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.eq(level.id)
                & DocumentWorkflowParticipant::id.ne(participant.id)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .exists()
        .await?;
    if !others {
        laravel::abort!(
            StatusCode::CONFLICT,
            format!(
                "{} is the only signatory in {}. Add someone to it first.",
                user.name,
                level.display_name()
            )
        );
    }

    // They never signed, so their boxes hold nothing to keep.
    DocumentWorkflowField::query()
        .filter(DocumentWorkflowField::document_workflow_participant_id.eq(participant.id))
        .delete()
        .await?;
    let updated = DocumentWorkflowParticipant::query()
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

    if level.status == WorkflowLevelStatus::Active {
        Box::pin(advance(&workflow, &level, actor)).await?;
    }

    notify(
        workflow.tenant_id,
        &[user.id],
        Notification {
            r#type: NotificationType::SignatoriesChanged,
            title: "You were removed as a signatory".to_string(),
            body: format!(
                "{} removed you from “{}”, so it no longer needs your signature: {reason}",
                actor.name, workflow.name
            ),
            path: None,
        },
    )
    .await?;
    tell_creator(
        &workflow,
        actor,
        &[user.id],
        format!(
            "{} removed {} from “{}” ({}): {reason}",
            actor.name,
            user.name,
            workflow.name,
            level.display_name()
        ),
    )
    .await?;

    DocumentWorkflow::find_or_fail(workflow.id).await
}

async fn locked(workflow_id: uuid::Uuid) -> laravel::Result<DocumentWorkflow> {
    let workflow = DocumentWorkflow::query()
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
    let level_ids = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    DocumentWorkflowParticipant::query()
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
    body: String,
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
            title: "Signatories changed".to_string(),
            body,
            path: Some(format!("/workflows/{}/approvals", workflow.id)),
        },
    )
    .await
}
