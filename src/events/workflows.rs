use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use laravel::queue::Queueable;
use serde::{Deserialize, Serialize};

/// Every signatory approved the workflow, so its signed copy can be made.
#[derive(Event, Queueable, Serialize, Deserialize)]
pub struct WorkflowApproved {
    pub workflow_id: uuid::Uuid,
}
