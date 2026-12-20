use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TelegramAccount, User, UserLog};

/// Disconnects their Telegram account: no more notifications go there.
#[delete(
    path = "/settings/telegram",
    group = Web,
    responses(StatusCode::FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(user: Authenticated<User>, inertia: Inertia) -> laravel::Result<HttpResponse> {
    let removed = TelegramAccount::query()
        .filter(TelegramAccount::user_id.eq(user.id))
        .delete()
        .await?;
    if removed > 0 {
        UserLog::record(user.id, None, Some(user.id), "telegram.disconnected", None).await?;
    }

    Ok(inertia
        .flash("message", Message::info(crate::tr!("settings.telegramIsDisconnected2")))
        .back())
}
