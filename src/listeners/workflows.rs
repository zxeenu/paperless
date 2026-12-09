use laravel::event::{Event, listener};
use laravel::queue::Attempt;

use crate::events::workflows::WorkflowApproved;
use crate::models::SigningSource;
use crate::signing::{self, Trigger};

const TRIES: u32 = 3;

/// Stamps the signatures into a signed copy of the approved workflow's document, keeping each try.
/// Once every try has failed, the workflow's history says so and the ops group hears which one.
pub struct MakeSignedCopy;

#[listener(queued, tries = 3, name = "app::listeners::workflows::make_signed_copy")]
impl MakeSignedCopy {
    async fn handle(event: Event<WorkflowApproved>, attempt: &Attempt) -> laravel::Result<()> {
        signing::attempt(
            event.workflow_id,
            Trigger {
                source: SigningSource::Queue,
                attempt: attempt.number(),
                will_retry: attempt.number() < TRIES,
                requested_by: None,
            },
        )
        .await
    }

    async fn failed(event: Event<WorkflowApproved>, error: &laravel::Error) {
        if let Err(recording) = signing::give_up(event.workflow_id, error).await {
            tracing::error!(%recording, workflow_id = %event.workflow_id, "Couldn't record the failed signed copy");
        }
    }
}
