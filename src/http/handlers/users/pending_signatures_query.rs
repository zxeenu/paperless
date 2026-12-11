use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::{Json, StatusCode};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::models::{
    DocumentWorkflowParticipant, DocumentWorkflowPolicy, TenantUser, User, UserPolicy, WorkflowAction,
    WorkflowLevelStatus,
};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct PendingSignaturesResponse {
    pub signatures: Vec<PendingSignature>,
}

/// A running workflow the member still has to sign.
#[derive(Serialize, schemars::JsonSchema)]
pub struct PendingSignature {
    pub participant_id: uuid::Uuid,
    pub workflow_id: uuid::Uuid,
    pub workflow_name: String,
    pub level_name: String,
    /// Whether it's their turn now, rather than in a later level.
    pub active: bool,
    /// Whether the viewer may put someone else in their place:
    /// `DocumentWorkflowPolicy::change_signatories`, while no recall is waiting.
    pub can_replace: bool,
}

/// The running workflows a member still has to sign, so whoever removes them from the
/// organization can replace them first. For those who may remove members (`UserPolicy::manage`).
#[get(
    path = "/users/{user}/pending-signatures",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    Bound(user): Bound<User>,
) -> laravel::Result<Json<PendingSignaturesResponse>> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    let mut signatures = Vec::new();
    for participant in DocumentWorkflowParticipant::awaiting(tenant_id, user.id).await? {
        let level = &*participant.document_workflow_level;
        let workflow = &*level.document_workflow;
        signatures.push(PendingSignature {
            participant_id: participant.id,
            workflow_id: workflow.id,
            workflow_name: workflow.name.clone(),
            level_name: level.display_name(),
            active: level.status == WorkflowLevelStatus::Active,
            can_replace: workflow.allows(WorkflowAction::ChangeSignatories)
                && viewer.can(DocumentWorkflowPolicy::change_signatories, workflow).await?,
        });
    }
    signatures.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.workflow_name.cmp(&b.workflow_name))
    });

    Ok(Json(PendingSignaturesResponse { signatures }))
}
