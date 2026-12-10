use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TelegramAccount, User};

/// Disconnects their Telegram account: no more notifications go there.
#[delete(
    path = "/settings/telegram",
    group = Web,
    responses(StatusCode::FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(user: Authenticated<User>, inertia: Inertia) -> laravel::Result<HttpResponse> {
    TelegramAccount::query()
        .filter(TelegramAccount::user_id.eq(user.id))
        .delete()
        .await?;

    Ok(inertia
        .flash("message", Message::info("Telegram is disconnected."))
        .back())
}
