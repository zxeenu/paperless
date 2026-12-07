use laravel::db::sqlx::types::uuid;
use laravel::event::Event;

/// Tells everyone in the organization that a document finished uploading, so their document
/// lists can refresh.
#[derive(Event)]
#[event(broadcast(private = "tenants.{tenant_id}.documents"))]
pub struct DocumentUploaded {
    pub document_id: uuid::Uuid,
    /// Picks the channel; the browser already knows which organization it's in.
    #[event(skip)]
    pub tenant_id: uuid::Uuid,
}
