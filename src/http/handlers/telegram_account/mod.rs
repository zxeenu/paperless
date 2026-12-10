//! The Telegram account a person connects for notifications, from Settings.

pub mod destroy_action;
pub mod store_action;

use crate::config::telegram::Telegram;
use crate::features;
use laravel::http::StatusCode;

/// The bot's username, while people can connect Telegram: the platform's `telegram` switch is on
/// and the bot is configured. Refuses with `404` otherwise.
pub(crate) async fn connectable_bot() -> laravel::Result<String> {
    match bot_to_connect().await? {
        Some(bot) => Ok(bot),
        None => laravel::abort!(StatusCode::NOT_FOUND),
    }
}

/// The bot's username, without the @, if people can connect Telegram now.
pub(crate) async fn bot_to_connect() -> laravel::Result<Option<String>> {
    if !laravel::feature::active(features::telegram).await? {
        return Ok(None);
    }
    let telegram = laravel::config().section::<Telegram>().clone();
    if telegram.bot_token.is_none() {
        return Ok(None);
    }

    Ok(telegram
        .bot_username
        .map(|name| name.trim().trim_start_matches('@').to_string())
        .filter(|name| !name.is_empty()))
}
