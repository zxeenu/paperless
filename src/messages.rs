//! Short messages for the person using the app, which the browser shows as notifications.
//!
//! Return one in a JSON response's `message` field to answer the request that caused it, or
//! push one to a user over Reverb with [`Message::send_to`] when it isn't tied to a response.

use laravel::db::sqlx::types::uuid;
use serde::{Deserialize, Serialize};

use crate::events::user_notified::UserNotified;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MessageType {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Message {
    pub r#type: MessageType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub message: String,
}

impl Message {
    pub fn info(message: impl Into<String>) -> Self {
        Self::new(MessageType::Info, message)
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self::new(MessageType::Warning, message)
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::new(MessageType::Error, message)
    }

    fn new(r#type: MessageType, message: impl Into<String>) -> Self {
        Self {
            r#type,
            title: None,
            message: message.into(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Shows the message in every tab the user has open.
    pub async fn send_to(self, user_id: uuid::Uuid) -> laravel::Result<()> {
        UserNotified { user_id, message: self }.dispatch().await
    }
}
