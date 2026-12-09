use laravel::feature;
use laravel::http::client;
use serde_json::json;

use crate::config::domains::Domains;
use crate::config::telegram::{Ops, Telegram};
use crate::features;
use crate::models::{DynamicPlatformConfig, PlatformConfigKey};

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

    send_message(chat_id, topic_id, html).await
}

/// Which app and server a message came from, so one group or bot can serve production, staging
/// and test runs. The marker tells the kind apart: `🟢 Paperless` from production, `🧪 Paperless`
/// from tests (` · CI` on a runner), and `🟡 Paperless · staging` from a server with
/// `telegram_server_name` on, named by the platform's `telegram_server_name` setting or else its
/// domain. Other environments get 🟡 too.
async fn source() -> laravel::Result<String> {
    let config = laravel::config();
    let environment = config.app.env.to_string();
    let named = feature::active(features::telegram_server_name).await?;
    let marker = match environment.as_str() {
        _ if named => "🟡",
        "production" => "🟢",
        "testing" => "🧪",
        _ => "🟡",
    };
    let server = if named {
        let name = DynamicPlatformConfig::text(PlatformConfigKey::TelegramServerName)
            .await?
            .unwrap_or_else(|| config.section::<Domains>().platform.clone());
        format!(" · {}", escape(&name))
    } else {
        String::new()
    };
    let runner = if config.section::<Ops>().ci.is_some() {
        " · CI"
    } else {
        ""
    };

    Ok(format!("{marker} <b>{}</b>{server}{runner}", escape(&config.app.name)))
}

/// Sends an HTML-formatted message to a chat, optionally into one of its topics, under a line
/// saying where it came from. Nothing is sent while the platform's `telegram` switch is off. Callers also check their own feature first:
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
        "text": format!("{}\n{html}", source().await?),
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
