use laravel::feature;
use laravel::http::client;
use serde_json::json;

use crate::config::telegram::{Ops, Telegram};
use crate::features;

/// Where an ops message goes in the ops group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpsTopic {
    Heartbeat,
    Alerts,
}

/// Posts to the ops group. Does nothing while the `ops_telegram` feature is off or the bot or
/// group isn't configured, so local development and tests need none of them.
pub async fn post_to_ops(topic: OpsTopic, html: &str) -> laravel::Result<()> {
    if !feature::active(features::ops_telegram).await? {
        return Ok(());
    }
    let telegram = laravel::config().section::<Telegram>().clone();
    let Some(chat_id) = telegram.ops_chat_id.as_deref() else {
        return Ok(());
    };
    let topic_id = match topic {
        OpsTopic::Heartbeat => telegram.heartbeat_topic_id,
        OpsTopic::Alerts => telegram.alerts_topic_id,
    };

    send_message(chat_id, topic_id, &format!("{}\n{html}", source())).await
}

/// Which app and environment a message came from, so one group can serve production, other
/// servers and test runs: `🟢 Paperless · production`, `🟡 Paperless · staging`, or
/// `🧪 Paperless · testing · CI` from a test runner.
fn source() -> String {
    let config = laravel::config();
    let environment = config.app.env.to_string();
    let marker = match environment.as_str() {
        "production" => "🟢",
        "testing" => "🧪",
        _ => "🟡",
    };
    let runner = if config.section::<Ops>().ci.is_some() {
        " · CI"
    } else {
        ""
    };

    format!(
        "{marker} <b>{}</b> · {}{runner}",
        escape(&config.app.name),
        escape(&environment)
    )
}

/// Sends an HTML-formatted message to a chat, optionally into one of its topics. Nothing is sent
/// while the platform's `telegram` switch is off. Callers also check their own feature first:
/// `ops_telegram` for the ops group, an organization's `telegram_notifications` for its members.
pub async fn send_message(chat_id: &str, topic_id: Option<i64>, html: &str) -> laravel::Result<()> {
    if !feature::active(features::telegram).await? {
        return Ok(());
    }
    let telegram = laravel::config().section::<Telegram>().clone();
    let Some(token) = telegram.bot_token.as_deref() else {
        return Ok(());
    };

    let mut message = json!({
        "chat_id": chat_id,
        "text": html,
        "parse_mode": "HTML",
        "link_preview_options": { "is_disabled": true },
    });
    if let Some(topic_id) = topic_id {
        message["message_thread_id"] = json!(topic_id);
    }

    client::post(format!("https://api.telegram.org/bot{token}/sendMessage"))
        .json(message)
        .ensure_successful()
        .await?;

    Ok(())
}

/// Escapes text for Telegram's HTML formatting.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
