use laravel::Enum;
use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::put;
use serde::{Deserialize, Serialize};

use super::{RecallDecision, decide};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, DocumentWorkflowRecall, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecallDecisionKind {
    Approve,
    Refuse,
}

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct RecallDecisionRequest {
    #[validate(required)]
    pub decision: RecallDecisionKind,
    /// Passed on to whoever asked for the recall.
    #[validate(max_length(1000))]
    pub comment: Option<String>,
}

/// Approves or refuses a request to recall a workflow.
#[put(
    path = "/workflow-recalls/{document_workflow_recall}",
    group = Web,
    body = RecallDecisionRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflowRecall>::new()),
    middleware(LockModel::<DocumentWorkflowRecall>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(recall): Bound<DocumentWorkflowRecall>,
    Valid(request): Valid<RecallDecisionRequest>,
) -> laravel::Result<HttpResponse> {
    let workflow = DocumentWorkflow::scoped(recall.tenant_id)
        .find_or_fail(recall.document_workflow_id)
        .await?;
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::decide_recall, &workflow).await?;

    let decision = match request.decision {
        RecallDecisionKind::Approve => RecallDecision::Approve,
        RecallDecisionKind::Refuse => RecallDecision::Refuse,
    };
    let comment = request
        .comment
        .map(|comment| comment.trim().to_string())
        .filter(|comment| !comment.is_empty());

    decide(recall.id, &user, decision, comment).await?;

    let message = match decision {
        RecallDecision::Approve => "You approved the recall. The workflow is recalled.",
        RecallDecision::Refuse => "You refused the recall. The workflow carries on.",
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
