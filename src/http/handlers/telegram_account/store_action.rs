use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use super::connectable_bot;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::telegram_account::normalize_username;
use crate::models::{TelegramAccount, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTelegramAccountRequest {
    /// Their Telegram username, with or without the @.
    #[validate(required, max_length(64))]
    pub username: String,
}

/// Starts connecting a Telegram account, replacing any connected before: next they press Start
/// on the bot.
#[post(
    path = "/settings/telegram",
    group = Web,
    body = StoreTelegramAccountRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<StoreTelegramAccountRequest>,
) -> laravel::Result<HttpResponse> {
    let bot = connectable_bot().await?;
    let username = normalize_username(&request.username);
    // Telegram's own rule: 5 to 32 letters, digits and underscores.
    let valid = (5..=32).contains(&username.len())
        && username
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    if !valid {
        let mut errors = InvalidInput::new();
        errors.add(
            "username",
            "That isn't a Telegram username: 5 to 32 letters, digits and underscores, such as @ada_lovelace.",
        );
        return Err(errors.into());
    }

    TelegramAccount::start(user.id, &username).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "Now open @{bot} in Telegram and press Start, then come back here."
            )),
        )
        .back())
}
