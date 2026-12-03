use laravel::event::Event;

#[derive(Event)]
#[event(broadcast(private = "documents.{document_id}"))]
pub struct DocumentUploaded {
    pub document_id: i64,
}
