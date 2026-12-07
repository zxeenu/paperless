use laravel::broadcast::{Broadcast, Channel};
use laravel::db::sqlx::types::uuid;
use laravel::event::Event;
use serde_json::Value;

use crate::messages::Message;

/// A [`Message`] for one user, sent to their private `users.{id}` channel.
#[derive(Event)]
#[event(broadcast)]
pub struct UserNotified {
    pub user_id: uuid::Uuid,
    pub message: Message,
}

impl Broadcast for UserNotified {
    fn broadcast_on(&self) -> laravel::Result<Vec<Channel>> {
        Ok(vec![Channel::private(format!("users.{}", self.user_id))?])
    }

    // The browser receives the message itself, the same shape as a response's `message`.
    fn broadcast_with(&self) -> laravel::Result<Value> {
        Ok(serde_json::to_value(&self.message)?)
    }
}
