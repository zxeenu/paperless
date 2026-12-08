use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User, WorkflowStatus};
use crate::signing;

/// Makes an approved workflow's signed copy now, when the queued attempt didn't. Runs in the
/// request, so whoever asked sees whether it worked.
#[post(
    path = "/workflows/{document_workflow}/signed-document",
    group = Web,
    responses(302, 403, 404, 409),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<HttpResponse> {
    user.authorize(DocumentWorkflowPolicy::retry_signing, &workflow).await?;

    if workflow.status != WorkflowStatus::Approved {
        laravel::abort!(409, "Only approved workflows have a signed copy.");
    }
    if workflow.signed_document_id.is_some() {
        laravel::abort!(409, "The signed copy has already been made.");
    }

    let message = match signing::sign(workflow.id).await {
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
