use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::model::Relation as _;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::EnsureTenantOwnership;
use crate::models::User;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowPolicy, WorkflowStatus,
};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct WorkflowResponse {
    pub id: uuid::Uuid,
    pub name: String,
    pub status: WorkflowStatus,
    pub levels: Vec<WorkflowLevelResponse>,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct WorkflowLevelResponse {
    pub id: uuid::Uuid,
    pub name: String,
    /// Days its signatories have to decide once it's active; `None` for no limit.
    pub sla_days: Option<i16>,
    pub signatories: Vec<WorkflowSignatoryResponse>,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct WorkflowSignatoryResponse {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

/// The workflow's levels and signatories, in order.
#[get(
    path = "/workflows/{document_workflow}",
    group = Web,
    responses(StatusCode::OK),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(mut workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Json<WorkflowResponse>> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::update, &workflow).await?;

    workflow
        .load(
            DocumentWorkflow::levels
                .query(|levels| {
                    levels
                        .filter(DocumentWorkflowLevel::deleted_at.is_null())
                        .order_by(DocumentWorkflowLevel::level.asc())
                })
                .with(
                    DocumentWorkflowLevel::participants
                        .query(|participants| {
                            participants
                                .filter(DocumentWorkflowParticipant::deleted_at.is_null())
                                .order_by(DocumentWorkflowParticipant::created_at.asc())
                        })
                        .with(DocumentWorkflowParticipant::user),
                ),
        )
        .await?;

    Ok(Json(WorkflowResponse {
        id: workflow.id,
        name: workflow.name.clone(),
        status: workflow.status,
        levels: workflow
            .levels
            .iter()
            .map(|level| WorkflowLevelResponse {
                id: level.id,
                name: level.name.clone().unwrap_or_else(|| format!("Level {}", level.level)),
                sla_days: level.sla_days,
                signatories: level
                    .participants
                    .iter()
                    .map(|participant| WorkflowSignatoryResponse {
                        id: participant.user_id,
                        name: participant.user.name.clone(),
                        email: participant.user.email.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }))
}
