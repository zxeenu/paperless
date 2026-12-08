use laravel::event::Event;
pub mod document_uploaded;
pub mod notifications;
pub mod signatures;
pub mod user_notified;
pub mod workflows;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}
