//! Taking back a running workflow. Its creator recalls it straight away, unless the
//! organization's [`RecallApprovalPolicy`] covers them: then the workflow waits in
//! `recall_pending`, with its decisions paused, until someone allowed to decide recall requests
//! approves (it's recalled) or refuses (it carries on where it was), or the creator withdraws.
//!
//! Every step locks the workflow row first, like decisions do, so a recall can't cross a
//! signatory's decision.

pub mod destroy_action;
pub mod store_action;
pub mod update_action;

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::StatusCode;
use laravel::model::create;
use serde_json::json;

use crate::http::handlers::workflows::approvals_page;
use crate::models::TenantOwned;
use crate::models::{
    AuditActorType, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowRecall, DocumentWorkflowReminder, NotificationType, PermissionName, RecallApprovalPolicy,
    RecallPolicy, RecallStatus, TenantUser, User, WorkflowAction, WorkflowLevelStatus, WorkflowStatus,
};
use crate::notifications::{Notification, notify};

/// What asking to recall a workflow led to.
#[derive(Debug, PartialEq, Eq)]
pub enum RecallOutcome {
    Recalled,
    AwaitingApproval,
    /// The organization requires approval, but no member may give it, so nothing changed.
    NobodyCanDecide,
}

#[derive(Clone, Copy)]
pub enum RecallDecision {
    Approve,
    Refuse,
}

/// Recalls the workflow for `actor`, or asks for approval when the organization requires it.
pub async fn request(workflow_id: uuid::Uuid, actor: &User, reason: String) -> laravel::Result<RecallOutcome> {
    db::transaction(async |_| Box::pin(request_in_transaction(workflow_id, actor, reason.clone())).await).await
}

async fn request_in_transaction(
    workflow_id: uuid::Uuid,
    actor: &User,
    reason: String,
) -> laravel::Result<RecallOutcome> {
    let workflow = locked(workflow_id).await?;
    workflow.ensure_allows(WorkflowAction::Recall)?;

    if !RecallApprovalPolicy::requires_approval(workflow.tenant_id, actor.id).await? {
        let recall = create!(DocumentWorkflowRecall {
            document_workflow_id: workflow.id,
            tenant_id: workflow.tenant_id,
            requested_by_user_id: actor.id,
            reason: Some(reason.clone()),
            status: RecallStatus::Approved,
            completed_at: Some(laravel::now()),
        })
        .await?;

        recall_workflow(&workflow, actor.id, RecallPolicy::Owner).await?;
        audit(
            &workflow,
            actor,
            "workflow.recalled",
            &recall,
            json!({ "reason": reason }),
        )
        .await?;
        tell_signatories(&workflow, actor, &reason).await?;

        return Ok(RecallOutcome::Recalled);
    }

    let deciders = deciders(workflow.tenant_id, actor.id).await?;
    if deciders.is_empty() {
        return Ok(RecallOutcome::NobodyCanDecide);
    }

    let recall = create!(DocumentWorkflowRecall {
        document_workflow_id: workflow.id,
        tenant_id: workflow.tenant_id,
        requested_by_user_id: actor.id,
        reason: Some(reason.clone()),
    })
    .await?;

    // Remembered, so a refused or withdrawn request puts the workflow back where it was.
    let updated = workflow
        .versioned_update()
        .previous_workflow_status(Some(workflow.status))
        .previous_current_level(workflow.current_level)
        .status(WorkflowStatus::RecallPending)
        .recall_policy(RecallPolicy::Approval)
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    audit(
        &workflow,
        actor,
        "recall.requested",
        &recall,
        json!({ "reason": reason }),
    )
    .await?;

    notify(
        workflow.tenant_id,
        &deciders,
        Notification {
            r#type: NotificationType::RecallRequested,
            title: crate::text!("notifications.aRecallNeedsYour"),
            body: crate::text!(
                "notifications.askedToRecall2",
                actor = actor.name,
                workflow = workflow.name,
                reason = reason
            ),
            path: Some(approvals_page::path(&workflow)),
        },
    )
    .await?;

    Ok(RecallOutcome::AwaitingApproval)
}

/// Approves or refuses a pending recall request.
pub async fn decide(
    recall_id: uuid::Uuid,
    actor: &User,
    decision: RecallDecision,
    comment: Option<String>,
) -> laravel::Result<DocumentWorkflow> {
    db::transaction(async |_| Box::pin(decide_in_transaction(recall_id, actor, decision, comment.clone())).await).await
}

async fn decide_in_transaction(
    recall_id: uuid::Uuid,
    actor: &User,
    decision: RecallDecision,
    comment: Option<String>,
) -> laravel::Result<DocumentWorkflow> {
    let (workflow, recall) = locked_with_pending(recall_id).await?;

    if recall.requested_by_user_id == actor.id {
        laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("workflows.youCantDecideYour"));
    }

    let (status, action) = match decision {
        RecallDecision::Approve => (RecallStatus::Approved, "recall.approved"),
        RecallDecision::Refuse => (RecallStatus::Rejected, "recall.refused"),
    };
    let now = laravel::now();

    let updated = DocumentWorkflowRecall::scoped(recall.tenant_id)
        .filter(DocumentWorkflowRecall::id.eq(recall.id) & DocumentWorkflowRecall::status.eq(RecallStatus::Pending))
        .update()
        .status(status)
        .reviewed_by_user_id(Some(actor.id))
        .reviewed_at(Some(now.clone()))
        .review_comment(comment.clone())
        .completed_at(Some(now))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    let requester = User::find_or_fail(recall.requested_by_user_id).await?;
    let reason = recall.reason.clone().unwrap_or_default();

    match decision {
        RecallDecision::Approve => {
            recall_workflow(&workflow, requester.id, RecallPolicy::Approval).await?;
            tell_signatories(&workflow, &requester, &reason).await?;
        }
        RecallDecision::Refuse => restore(&workflow).await?,
    }

    audit(&workflow, actor, action, &recall, json!({ "comment": comment })).await?;

    let (title, body) = match (decision, &comment) {
        (RecallDecision::Approve, None) => (
            crate::text!("notifications.recallApproved"),
            crate::text!(
                "notifications.recallApprovedBody",
                actor = actor.name,
                workflow = workflow.name
            ),
        ),
        (RecallDecision::Approve, Some(comment)) => (
            crate::text!("notifications.recallApproved"),
            crate::text!(
                "notifications.recallApprovedBodyWithComment",
                actor = actor.name,
                workflow = workflow.name,
                comment = comment
            ),
        ),
        (RecallDecision::Refuse, None) => (
            crate::text!("notifications.recallRefused"),
            crate::text!(
                "notifications.recallRefusedBody",
                actor = actor.name,
                workflow = workflow.name
            ),
        ),
        (RecallDecision::Refuse, Some(comment)) => (
            crate::text!("notifications.recallRefused"),
            crate::text!(
                "notifications.recallRefusedBodyWithComment",
                actor = actor.name,
                workflow = workflow.name,
                comment = comment
            ),
        ),
    };
    notify(
        workflow.tenant_id,
        &[requester.id],
        Notification {
            r#type: NotificationType::RecallDecided,
            title,
            body,
            path: Some(approvals_page::path(&workflow)),
        },
    )
    .await?;

    DocumentWorkflow::scoped(workflow.tenant_id)
        .find_or_fail(workflow.id)
        .await
}

/// Withdraws the actor's own pending request, putting the workflow back where it was.
pub async fn withdraw(recall_id: uuid::Uuid, actor: &User) -> laravel::Result<()> {
    db::transaction(async |_| {
        let (workflow, recall) = locked_with_pending(recall_id).await?;

        if recall.requested_by_user_id != actor.id {
            laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("workflows.onlyWhoeverAskedFor"));
        }

        let updated = DocumentWorkflowRecall::scoped(recall.tenant_id)
            .filter(DocumentWorkflowRecall::id.eq(recall.id) & DocumentWorkflowRecall::status.eq(RecallStatus::Pending))
            .update()
            .status(RecallStatus::Cancelled)
            .completed_at(Some(laravel::now()))
            .await?;
        laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

        restore(&workflow).await?;
        audit(&workflow, actor, "recall.withdrawn", &recall, json!({})).await
    })
    .await
}

async fn locked(workflow_id: uuid::Uuid) -> laravel::Result<DocumentWorkflow> {
    // Re-read under a lock; the id is of a workflow the route already checked is this organization's.
    DocumentWorkflow::unscoped()
        .filter(DocumentWorkflow::id.eq(workflow_id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
}

/// The recall's workflow, locked, and the recall read again under that lock, so it's still
/// pending and the workflow still waits on it.
async fn locked_with_pending(recall_id: uuid::Uuid) -> laravel::Result<(DocumentWorkflow, DocumentWorkflowRecall)> {
    // The id is of a recall the route already checked is this organization's.
    let workflow_id = DocumentWorkflowRecall::unscoped()
        .find_or_fail(recall_id)
        .await?
        .document_workflow_id;
    let workflow = locked(workflow_id).await?;
    workflow.ensure_allows(WorkflowAction::DecideRecall)?;

    // Read again under the workflow's lock, and checked below.
    let recall = DocumentWorkflowRecall::unscoped().find_or_fail(recall_id).await?;
    recall.ensure_belongs_to(workflow.tenant_id)?;
    if recall.status != RecallStatus::Pending {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("workflows.thisRecallRequestWas"));
    }

    Ok((workflow, recall))
}

/// Ends the workflow as recalled. Levels that never started are skipped; earlier decisions stay.
async fn recall_workflow(
    workflow: &DocumentWorkflow,
    recalled_by: uuid::Uuid,
    policy: RecallPolicy,
) -> laravel::Result<()> {
    let now = laravel::now();
    // A pending request leaves `current_level` alone, so it's where the workflow stopped.
    let level = workflow.current_level;

    DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::level.gt(level.unwrap_or_default())
                & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Pending)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .update()
        .status(WorkflowLevelStatus::Skipped)
        .await?;

    let updated = workflow
        .versioned_update()
        .status(WorkflowStatus::Recalled)
        .previous_workflow_status(None::<WorkflowStatus>)
        .previous_current_level(None::<i16>)
        .recall_policy(policy)
        .recalled_at(Some(now.clone()))
        .recalled_by_user_id(Some(recalled_by))
        .completed_at(Some(now))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;
    DocumentWorkflowReminder::cancel_for_workflow(workflow).await?;

    Ok(())
}

/// Puts a workflow waiting on a recall back into the state it was in when the recall was asked.
async fn restore(workflow: &DocumentWorkflow) -> laravel::Result<()> {
    let updated = workflow
        .versioned_update()
        .status(workflow.previous_workflow_status.unwrap_or(WorkflowStatus::Pending))
        .current_level(workflow.previous_current_level.or(workflow.current_level))
        .previous_workflow_status(None::<WorkflowStatus>)
        .previous_current_level(None::<i16>)
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    Ok(())
}

/// Members allowed to decide recall requests, other than the requester.
async fn deciders(tenant_id: uuid::Uuid, requester_id: uuid::Uuid) -> laravel::Result<Vec<uuid::Uuid>> {
    let members = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.ne(requester_id))
        .pluck(TenantUser::user_id)
        .await?;
    let users = User::query().filter(User::id.is_in(&members)).get().await?;

    let mut deciders = Vec::new();
    for user in users {
        if !user.is_disabled() && user.has_permission(tenant_id, PermissionName::DecideRecalls).await? {
            deciders.push(user.id);
        }
    }

    Ok(deciders)
}

/// Tells everyone who signs in the workflow, at any level, that it was recalled.
async fn tell_signatories(workflow: &DocumentWorkflow, recalled_by: &User, reason: &str) -> laravel::Result<()> {
    let level_ids = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;
    let signatories = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowParticipant::user_id)
        .await?;

    notify(
        workflow.tenant_id,
        &signatories,
        Notification {
            r#type: NotificationType::WorkflowRecalled,
            title: crate::text!("notifications.workflowRecalled2"),
            body: crate::text!(
                "notifications.recalledSoItNo",
                recalledBy = recalled_by.name,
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
    recall: &DocumentWorkflowRecall,
    metadata: serde_json::Value,
) -> laravel::Result<()> {
    create!(DocumentWorkflowAuditLog {
        document_workflow_id: workflow.id,
        tenant_id: workflow.tenant_id,
        actor_type: AuditActorType::User,
        user_id: Some(actor.id),
        action: action,
        subject_type: Some("document_workflow_recall"),
        subject_id: Some(recall.id),
        metadata: Some(metadata),
    })
    .await?;

    Ok(())
}
