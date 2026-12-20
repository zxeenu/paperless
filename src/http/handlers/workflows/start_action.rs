use laravel::auth::{Authenticated, Authorizable};
use laravel::db::{self, sqlx::types::uuid};
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::model::{Relation as _, create};
use laravel::routing::Bound;
use route_macros::post;
use serde::Serialize;
use serde_json::json;

use super::readiness::{describe_missing_boxes, signatories_without_boxes};
use super::review_page;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{
    AuditActorType, Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, DocumentWorkflowPolicy, DocumentWorkflowReminder, Language, NotificationType,
    TenantAlias, User, UserAlias, WorkflowAction, WorkflowLevelStatus, WorkflowStatus,
};
use crate::notifications::{Notification, notify};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct StartWorkflowResponse {
    pub id: uuid::Uuid,
    pub status: WorkflowStatus,
}

/// Starts a draft workflow: its first level becomes active and that level's signatories are
/// told their signature is needed.
#[post(
    path = "/workflows/{document_workflow}/start",
    group = Web,
    responses(StatusCode::OK, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Json<StartWorkflowResponse>> {
    user.authorize(DocumentWorkflowPolicy::update, &workflow).await?;

    let workflow = start(workflow.id, &user).await?;

    Ok(Json(StartWorkflowResponse {
        id: workflow.id,
        status: workflow.status,
    }))
}

pub(crate) async fn start(workflow_id: uuid::Uuid, actor: &User) -> laravel::Result<DocumentWorkflow> {
    // Boxed: the body's state is large enough to overflow a thread's stack in debug builds, even
    // while the future is being built, so it never lives on the stack.
    db::transaction(async |_| Box::pin(start_in_transaction(workflow_id, actor)).await).await
}

async fn start_in_transaction(workflow_id: uuid::Uuid, actor: &User) -> laravel::Result<DocumentWorkflow> {
    // Every check reads what's committed now, under a lock, so two starts can't both pass.
    // Re-read under a lock; the id is of a workflow the route already checked is this organization's.
    let workflow = DocumentWorkflow::unscoped()
        .filter(DocumentWorkflow::id.eq(workflow_id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    workflow.ensure_allows(WorkflowAction::Start)?;
    TenantAlias::ensure_named_for_audit_trail(workflow.tenant_id, &workflow.audit_trail_languages).await?;
    ensure_creator_named_for_audit_trail(&workflow, actor).await?;

    if let Some(names) = signatories_without_boxes(workflow.tenant_id, &[workflow.id])
        .await?
        .remove(&workflow.id)
    {
        laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, describe_missing_boxes(&names));
    }

    let document = Document::scoped(workflow.tenant_id)
        .find_or_fail(workflow.original_document_id)
        .await?;

    if document.upload_ended.is_none() || document.deleted_at.is_some() || document.deactivated_at.is_some() {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("workflows.theDocumentIsNo"));
    }

    let mut first_level = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .first()
        .await?
        .ok_or_else(|| {
            laravel::abort_with(
                StatusCode::UNPROCESSABLE_ENTITY,
                crate::tr!("workflows.theWorkflowNeedsAt"),
            )
        })?;

    first_level
        .load(
            DocumentWorkflowLevel::participants
                .query(|participants| participants.filter(DocumentWorkflowParticipant::deleted_at.is_null()))
                .with(DocumentWorkflowParticipant::user),
        )
        .await?;

    if first_level.participants.is_empty() {
        laravel::abort!(
            StatusCode::UNPROCESSABLE_ENTITY,
            crate::tr!("workflows.theFirstApprovalLevel")
        );
    }

    let now = laravel::now();

    // The document's hash is kept so the signed output can be checked against what was sent.
    let updated = workflow
        .versioned_update()
        .status(WorkflowStatus::Pending)
        .current_level(Some(first_level.level))
        .started_at(Some(now.clone()))
        .original_document_sha256(document.sha256.clone())
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    let updated = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::id.eq(first_level.id)
                & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Pending),
        )
        .update()
        .status(WorkflowLevelStatus::Active)
        .activated_at(Some(now))
        .await?;
    laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

    let participant_ids: Vec<_> = first_level
        .participants
        .iter()
        .map(|participant| participant.id)
        .collect();
    DocumentWorkflowReminder::schedule(&workflow, &first_level, &participant_ids).await?;

    create!(DocumentWorkflowAuditLog {
        document_workflow_id: workflow.id,
        tenant_id: workflow.tenant_id,
        actor_type: AuditActorType::User,
        user_id: Some(actor.id),
        action: "workflow.started",
        subject_type: Some("document_workflow_level"),
        subject_id: Some(first_level.id),
        metadata: Some(json!({ "level": first_level.level })),
    })
    .await?;

    // Broadcasts sent inside the transaction wait for it to commit, so nobody is told about
    // a start that rolled back.
    let level_name = first_level
        .name
        .clone()
        .unwrap_or_else(|| format!("Level {}", first_level.level));

    let signatories: Vec<_> = first_level
        .participants
        .iter()
        .map(|participant| participant.user_id)
        .collect();
    notify(
        workflow.tenant_id,
        &signatories,
        Notification {
            r#type: NotificationType::SignatureRequested,
            title: crate::text!("notifications.yourSignatureIsNeeded"),
            body: crate::text!(
                "notifications.askedYouToSign",
                actor = actor.name,
                filename = document.original_filename,
                levelName = level_name
            ),
            path: Some(review_page::path(&workflow)),
        },
    )
    .await?;

    let count = first_level.participants.len();
    let started = if count == 1 {
        crate::tr!(
            "workflows.wentToOneSignatory",
            workflow = workflow.name,
            levelName = level_name
        )
    } else {
        crate::tr!(
            "workflows.wentToSignatories",
            workflow = workflow.name,
            count = count,
            levelName = level_name
        )
    };
    Message::info(started)
        .title(crate::tr!("workflows.workflowStarted"))
        .send_to(actor.id)
        .await?;

    DocumentWorkflow::scoped(workflow.tenant_id)
        .find_or_fail(workflow.id)
        .await
}

/// Refuses (`409`) while whoever created the workflow has no name in a language besides English
/// the audit trail is written in, since it names them.
async fn ensure_creator_named_for_audit_trail(workflow: &DocumentWorkflow, actor: &User) -> laravel::Result<()> {
    if workflow.created_by_user_id == actor.id {
        return UserAlias::ensure_named_for_audit_trail(actor.id, &workflow.audit_trail_languages).await;
    }

    let missing =
        UserAlias::missing_for_audit_trail(workflow.created_by_user_id, &workflow.audit_trail_languages).await?;
    if !missing.is_empty() {
        let creator = User::find_or_fail(workflow.created_by_user_id).await?;
        laravel::abort!(
            StatusCode::CONFLICT,
            crate::tr!(
                "workflows.needsToAddTheir",
                creator = creator.name,
                missing = Language::names(&missing)
            )
        );
    }

    Ok(())
}
