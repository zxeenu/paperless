use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use laravel::queue::Queueable;
use serde::{Deserialize, Serialize};

/// Every signatory approved the workflow, so its signed copy can be made.
#[derive(Event, Queueable, Serialize, Deserialize)]
pub struct WorkflowApproved {
    pub workflow_id: uuid::Uuid,
}

/// Something about a workflow changed (each change writes an audit entry), so pages showing it
/// can refresh. Only its id goes out; each page reloads what its viewer may see.
#[derive(Event)]
#[event(broadcast(private = "tenants.{tenant_id}.workflows"))]
pub struct WorkflowChanged {
    pub workflow_id: uuid::Uuid,
    /// Picks the channel; the browser already knows which organization it's in.
    #[event(skip)]
    pub tenant_id: uuid::Uuid,
}
