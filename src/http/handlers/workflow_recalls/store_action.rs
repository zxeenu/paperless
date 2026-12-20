use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use super::{RecallOutcome, request};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct RecallRequest {
    /// Why the workflow is being taken back. Signatories and whoever decides the request see it.
    #[validate(required, max_length(1000))]
    pub reason: String,
}

/// Recalls a running workflow, or asks for approval to when the organization requires it.
#[post(
    path = "/workflows/{document_workflow}/recalls",
    group = Web,
    body = RecallRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
    Valid(input): Valid<RecallRequest>,
) -> laravel::Result<HttpResponse> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::recall, &workflow).await?;

    let reason = input.reason.trim().to_string();
    if reason.is_empty() {
        laravel::abort!(
            StatusCode::UNPROCESSABLE_ENTITY,
            crate::tr!("workflows.giveAReasonForRecalling")
        );
    }

    let message = match request(workflow.id, &user, reason).await? {
        RecallOutcome::Recalled => Message::info(crate::tr!("workflows.theWorkflowIsRecalled")),
        RecallOutcome::AwaitingApproval => Message::info(crate::tr!("workflows.yourRecallRequestIs")),
        RecallOutcome::NobodyCanDecide => Message::warning(crate::tr!("workflows.recallsHereNeedApproval")),
    };

    Ok(inertia.flash("message", message).back())
}
