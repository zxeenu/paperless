use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use laravel::queue::Queueable;
use serde::{Deserialize, Serialize};

/// A logo image finished uploading to storage, and still needs checking before it's shown.
#[derive(Event, Queueable, Serialize, Deserialize)]
pub struct LogoUploaded {
    pub document_id: uuid::Uuid,
}

/// The uploaded logo was checked: made the organization's logo, or turned away. Sent to whoever
/// uploaded it, which may be a platform admin outside the organization.
#[derive(Event)]
#[event(broadcast(presence = "users.{user_id}"))]
pub struct LogoProcessed {
    #[event(skip)]
    pub user_id: uuid::Uuid,
    pub saved: bool,
    /// Why it was turned away, to show where it was uploaded.
    pub reason: Option<String>,
}
