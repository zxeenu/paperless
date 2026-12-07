use laravel::event::Event;
pub mod document_uploaded;
pub mod signatures;
pub mod user_notified;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}
