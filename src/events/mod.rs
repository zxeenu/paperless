use laravel::event::Event;
pub mod document_uploaded;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}
