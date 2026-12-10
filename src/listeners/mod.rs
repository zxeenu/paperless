pub mod logos;
pub mod signatures;
pub mod workflows;

use laravel::event::{Event, listener};

use crate::events::ExampleEvent;

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}
