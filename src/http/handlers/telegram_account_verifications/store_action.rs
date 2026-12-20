use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::handlers::telegram_account::connectable_bot;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::telegram_account::CodeProblem;
use crate::models::{TelegramAccount, User, UserLog};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct VerifyTelegramAccountRequest {
    #[validate(required, max_length(16))]
    pub code: String,
}

/// Connects their Telegram account once they enter the code the bot sent.
#[post(
    path = "/settings/telegram/verification",
    group = Web,
    body = VerifyTelegramAccountRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<VerifyTelegramAccountRequest>,
) -> laravel::Result<HttpResponse> {
    connectable_bot().await?;
    let Some(account) = TelegramAccount::for_user(user.id).await? else {
        laravel::abort!(StatusCode::NOT_FOUND);
    };

    let code: String = request.code.chars().filter(char::is_ascii_digit).collect();
    if let Err(problem) = account.verify(&code).await? {
        let mut errors = InvalidInput::new();
        errors.add(
            "code",
            match problem {
                CodeProblem::TooManyAttempts => crate::tr!("settings.tooManyWrongCodes"),
                CodeProblem::Expired => crate::tr!("settings.codeExpired"),
                CodeProblem::Wrong => crate::tr!("settings.telegramCodeWrong"),
            },
        );
        return Err(errors.into());
    }

    UserLog::record(
        user.id,
        None,
        Some(user.id),
        "telegram.connected",
        Some(serde_json::json!({ "username": format!("@{}", account.username) })),
    )
    .await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("settings.telegramIsConnected2")))
        .back())
}
