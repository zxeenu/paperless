use laravel::db::sqlx::types::uuid;
use laravel::event::Event;

use crate::notifications::InboxItem;

/// A notification landed in someone's inbox, so their open tabs show it and bump the bell
/// without waiting for a reload.
#[derive(Event)]
#[event(broadcast(presence = "users.{user_id}"))]
pub struct InboxNotificationArrived {
    #[event(skip)]
    pub user_id: uuid::Uuid,
    pub notification: InboxItem,
}
