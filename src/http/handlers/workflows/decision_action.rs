use laravel::Enum;
use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;
use serde::{Deserialize, Serialize};

use super::approval::{self, Decision};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, User, WorkflowStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    Approve,
    Reject,
}

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct DecisionRequest {
    #[validate(required)]
    pub decision: DecisionKind,
    /// Why the document is rejected; required to reject.
    #[validate(max_length(1000))]
    pub reason: Option<String>,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct DecisionResponse {
    pub id: uuid::Uuid,
    pub status: WorkflowStatus,
    pub message: Message,
}

/// Approves or rejects the workflow as a signatory in its active level. What approving involves,
/// such as signing, depends on the workflow's type.
#[post(
    path = "/workflows/{document_workflow}/decision",
    group = Web,
    body = DecisionRequest,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
    Valid(request): Valid<DecisionRequest>,
) -> laravel::Result<Json<DecisionResponse>> {
    let decision = match request.decision {
        DecisionKind::Approve => Decision::Approve,
        DecisionKind::Reject => {
            let reason = request
                .reason
                .map(|reason| reason.trim().to_string())
                .unwrap_or_default();

            if reason.is_empty() {
                laravel::abort!(StatusCode::UNPROCESSABLE_ENTITY, "Give a reason for rejecting.");
            }

            Decision::Reject { reason }
        }
    };

    let approving = matches!(decision, Decision::Approve);
    let workflow = approval::decide(workflow.id, &user, decision).await?;

    let message = match (approving, workflow.status) {
        (true, WorkflowStatus::Approved) => Message::info("You signed the last approval; the workflow is approved."),
        (true, _) => Message::info("Your approval is recorded."),
        (false, _) => Message::info("You rejected the workflow."),
    };

    Ok(Json(DecisionResponse {
        id: workflow.id,
        status: workflow.status,
        message,
    }))
}
