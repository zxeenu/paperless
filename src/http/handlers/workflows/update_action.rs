use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use std::collections::{HashMap, HashSet};

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::Json;
use laravel::model::create;
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::put;
use serde::Serialize;

use super::draft::{SaveWorkflowRequest, changes, ensure_signatories_are_members, ensure_slas_fit, snapshot};
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::models::User;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, DocumentWorkflowPolicy, WorkflowAction,
};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct UpdateWorkflowResponse {
    pub id: uuid::Uuid,
}

/// Changes the name, levels, and signatories of a workflow that hasn't started.
///
/// Signatories who stay in the workflow keep their placed boxes, even when they move to
/// another level; removed signatories lose theirs.
#[put(
    path = "/workflows/{document_workflow}",
    group = Web,
    body = SaveWorkflowRequest,
    responses(StatusCode::OK),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
    request: ValidRequest<SaveWorkflowRequest>,
) -> laravel::Result<Json<UpdateWorkflowResponse>> {
    user.authorize(DocumentWorkflowPolicy::update, &workflow).await?;

    workflow.ensure_allows(WorkflowAction::Edit)?;

    ensure_signatories_are_members(workflow.tenant_id, &request.levels).await?;
    ensure_slas_fit(workflow.tenant_id, &request.levels).await?;

    update_draft(&workflow, &user, &request).await?;

    Ok(Json(UpdateWorkflowResponse { id: workflow.id }))
}

async fn update_draft(workflow: &DocumentWorkflow, actor: &User, request: &SaveWorkflowRequest) -> laravel::Result<()> {
    db::transaction(async |_| {
        let before = snapshot(workflow.tenant_id, workflow.id).await?;

        let existing_levels = DocumentWorkflowLevel::scoped(workflow.tenant_id)
            .filter(
                DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                    & DocumentWorkflowLevel::deleted_at.is_null(),
            )
            .order_by(DocumentWorkflowLevel::level.asc())
            .get()
            .await?;

        let existing_level_ids: Vec<uuid::Uuid> = existing_levels.iter().map(|level| level.id).collect();

        let mut participants_by_user: HashMap<uuid::Uuid, DocumentWorkflowParticipant> =
            DocumentWorkflowParticipant::scoped(workflow.tenant_id)
                .filter(DocumentWorkflowParticipant::document_workflow_level_id.is_in(&existing_level_ids))
                .get()
                .await?
                .into_iter()
                .map(|participant| (participant.user_id, participant))
                .collect();

        // Reuse levels by position, so kept signatories only change level when they moved.
        for (index, level) in request.levels.iter().enumerate() {
            let number = index as i16 + 1;
            let name = Some(level.name.trim().to_string());

            let level_id = match existing_levels.get(index) {
                Some(existing) => {
                    DocumentWorkflowLevel::scoped(workflow.tenant_id)
                        .filter(DocumentWorkflowLevel::id.eq(existing.id))
                        .update()
                        .name(name)
                        .level(number)
                        .sla_days(level.sla_days)
                        .await?;

                    existing.id
                }
                None => {
                    create!(DocumentWorkflowLevel {
                        document_workflow_id: workflow.id,
                        tenant_id: workflow.tenant_id,
                        level: number,
                        name: name,
                        sla_days: level.sla_days,
                    })
                    .await?
                    .id
                }
            };

            for user_id in &level.user_ids {
                match participants_by_user.remove(user_id) {
                    Some(participant) if participant.document_workflow_level_id != level_id => {
                        DocumentWorkflowParticipant::scoped(workflow.tenant_id)
                            .filter(DocumentWorkflowParticipant::id.eq(participant.id))
                            .update()
                            .document_workflow_level_id(level_id)
                            .await?;
                    }
                    Some(_) => {}
                    None => {
                        create!(DocumentWorkflowParticipant {
                            document_workflow_level_id: level_id,
                            tenant_id: workflow.tenant_id,
                            user_id: *user_id,
                        })
                        .await?;
                    }
                }
            }
        }

        // Whoever is left wasn't in the request. A draft has no decisions to keep, so their
        // rows and boxes are removed rather than soft-deleted.
        let removed: Vec<uuid::Uuid> = participants_by_user
            .values()
            .map(|participant| participant.id)
            .collect();

        DocumentWorkflowField::scoped(workflow.tenant_id)
            .filter(DocumentWorkflowField::document_workflow_participant_id.is_in(&removed))
            .delete()
            .await?;
        DocumentWorkflowParticipant::scoped(workflow.tenant_id)
            .filter(DocumentWorkflowParticipant::id.is_in(&removed))
            .delete()
            .await?;

        let surplus_levels: HashSet<uuid::Uuid> = existing_levels
            .iter()
            .skip(request.levels.len())
            .map(|level| level.id)
            .collect();

        DocumentWorkflowLevel::scoped(workflow.tenant_id)
            .filter(DocumentWorkflowLevel::id.is_in(&surplus_levels))
            .delete()
            .await?;

        let updated = workflow
            .versioned_update()
            .name(request.name.trim().to_string())
            .max_level(request.levels.len() as i16)
            .await?;

        laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

        // Only what changed, and nothing when saving changed nothing.
        let after = snapshot(workflow.tenant_id, workflow.id).await?;
        if let Some(changes) = changes(&workflow.name, request.name.trim(), &before, &after) {
            DocumentWorkflowAuditLog::record(workflow, actor, "workflow.updated", Some(changes)).await?;
        }

        Ok(())
    })
    .await
}
