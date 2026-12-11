use laravel::db::sqlx::types::uuid;
use laravel::event::Event;

/// Tells everyone in the organization that a document finished uploading, so their document
/// lists can refresh.
#[derive(Event)]
#[event(broadcast(presence = "tenants.{tenant_id}.documents"))]
pub struct DocumentUploaded {
    pub document_id: uuid::Uuid,
    /// Picks the channel; the browser already knows which organization it's in.
    #[event(skip)]
    pub tenant_id: uuid::Uuid,
}

/// An uploaded file passed its checks and waits for the malware scan, so document lists show it's
/// being checked.
#[derive(Event)]
#[event(broadcast(presence = "tenants.{tenant_id}.documents"))]
pub struct DocumentScanning {
    pub document_id: uuid::Uuid,
    #[event(skip)]
    pub tenant_id: uuid::Uuid,
}

/// An uploaded file was turned away, such as for not being a PDF, so document lists drop the
/// upload they were showing. The uploader is told why separately.
#[derive(Event)]
#[event(broadcast(presence = "tenants.{tenant_id}.documents"))]
pub struct DocumentRefused {
    pub document_id: uuid::Uuid,
    #[event(skip)]
    pub tenant_id: uuid::Uuid,
}
