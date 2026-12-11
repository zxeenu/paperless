use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use laravel::queue::Queueable;
use serde::{Deserialize, Serialize};

/// A signature image finished uploading to storage, and still needs checking before it's used.
#[derive(Event, Queueable, Serialize, Deserialize)]
pub struct SignatureUploaded {
    pub document_id: uuid::Uuid,
}

/// The uploaded signature was checked: saved as the user's signature, or turned away.
#[derive(Event)]
#[event(broadcast(presence = "users.{user_id}"))]
pub struct SignatureProcessed {
    #[event(skip)]
    pub user_id: uuid::Uuid,
    pub saved: bool,
    /// Why it was turned away, to show where it was uploaded.
    pub reason: Option<String>,
}
