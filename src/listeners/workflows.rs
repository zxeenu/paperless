use laravel::event::{Event, listener};

use crate::events::workflows::WorkflowApproved;

/// Stamps the signatures into a signed copy of the approved workflow's document.
#[listener(queued, tries = 3)]
pub async fn make_signed_copy(event: Event<WorkflowApproved>) -> laravel::Result<()> {
    crate::signing::sign(event.workflow_id).await
}
