use laravel::db::sqlx::types::uuid;
use laravel::event::Event;

#[derive(Event)]
#[event(broadcast(private = "documents.{document_id}"))]
pub struct DocumentUploaded {
    pub document_id: uuid::Uuid,
}
