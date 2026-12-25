use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use laravel::queue::Queueable;
use serde::{Deserialize, Serialize};

/// A transfer slip finished uploading and passed the malware scan, and still needs checking
/// before it goes for review.
#[derive(Event, Queueable, Serialize, Deserialize)]
pub struct PaymentSlipUploaded {
    pub document_id: uuid::Uuid,
}

/// The uploaded slip was checked: sent for review, or turned away. Sent to whoever uploaded it.
#[derive(Event)]
#[event(broadcast(presence = "users.{user_id}"))]
pub struct PaymentSlipProcessed {
    #[event(skip)]
    pub user_id: uuid::Uuid,
    pub saved: bool,
    /// Why it was turned away.
    pub reason: Option<String>,
}
