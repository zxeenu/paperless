use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User, WorkflowAction};
use crate::signing::{self, Trigger};

/// Makes an approved workflow's signed copy now, when the queued attempt didn't. Runs in the
/// request, so whoever asked sees whether it worked.
#[post(
    path = "/workflows/{document_workflow}/signed-document",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<HttpResponse> {
    user.authorize(DocumentWorkflowPolicy::retry_signing, &workflow).await?;

    workflow.ensure_allows(WorkflowAction::MakeSignedCopy)?;
    if workflow.signed_document_id.is_some() {
        laravel::abort!(StatusCode::CONFLICT, "The signed copy has already been made.");
    }

    let message = match signing::attempt(workflow.id, Trigger::retry_by(user.id)).await {
        Ok(()) => Message::info("The signed copy is ready.").title("Signed copy made"),
        Err(error) => {
            tracing::error!(%error, workflow_id = %workflow.id, "Retrying the signed copy failed");
            Message::error(
                "It couldn't be made this time. The reason is in the server log; try again, or ask an administrator.",
            )
            .title("Signed copy not made")
        }
    };

    Ok(inertia.flash("message", message).back())
}
