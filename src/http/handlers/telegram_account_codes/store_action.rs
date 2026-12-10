use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::post;

use crate::http::handlers::telegram_account::connectable_bot;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TelegramAccount, TelegramConnection, User};

/// Once they pressed Start on the bot, sends them a code there to enter here. Sending again
/// replaces the code.
#[post(
    path = "/settings/telegram/code",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(user: Authenticated<User>, inertia: Inertia) -> laravel::Result<HttpResponse> {
    let bot = connectable_bot().await?;
    let Some(mut account) = TelegramAccount::for_user(user.id).await? else {
        laravel::abort!(StatusCode::NOT_FOUND);
    };
    if account.status() == TelegramConnection::Connected {
        return Ok(inertia.back());
    }

    let message = if account.send_code().await? {
        Message::info(format!("@{bot} sent you a code in Telegram. Enter it here."))
    } else {
        Message::warning(format!(
            "@{bot} hasn't seen your Start from @{} yet. Open the bot with the button, press Start, then try again.",
            account.username
        ))
    };

    Ok(inertia.flash("message", message).back())
}
