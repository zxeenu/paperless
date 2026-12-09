use laravel::db::sqlx::types::uuid;
use laravel::hash;
use laravel::model::{create, model};
use laravel::time::{Timestamp, ToSpan};

use crate::telegram;

/// How many wrong codes are accepted before a new one must be sent.
pub const MAX_CODE_ATTEMPTS: i32 = 5;

/// The Telegram account a person connected for notifications. It reaches them only once they
/// pressed Start on the bot and entered the code it sent, which proves the account is theirs.
#[model]
pub struct TelegramAccount {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    /// Lowercase, without the @.
    pub username: String,
    /// In the link to the bot, so the Start can be matched to this connection.
    pub start_token: String,
    pub telegram_user_id: Option<i64>,
    pub chat_id: Option<i64>,
    pub code_hash: Option<String>,
    pub code_expires_at: Option<Timestamp>,
    pub attempts: i32,
    pub verified_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Where a connection stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TelegramConnection {
    /// The username is saved; waiting for them to press Start on the bot.
    WaitingForStart,
    /// The bot sent them a code to enter.
    CodeSent,
    Connected,
}

/// Why a code wasn't accepted.
#[derive(Debug, PartialEq, Eq)]
pub enum CodeProblem {
    TooManyAttempts,
    Expired,
    Wrong,
}

impl TelegramAccount {
    pub async fn for_user(user_id: uuid::Uuid) -> laravel::Result<Option<Self>> {
        TelegramAccount::query()
            .filter(TelegramAccount::user_id.eq(user_id))
            .first()
            .await
    }

    /// Starts connecting `username`, replacing any account the person connected before.
    pub async fn start(user_id: uuid::Uuid, username: &str) -> laravel::Result<Self> {
        TelegramAccount::query()
            .filter(TelegramAccount::user_id.eq(user_id))
            .delete()
            .await?;

        create!(TelegramAccount {
            user_id: user_id,
            username: normalize_username(username),
            start_token: laravel::str::random(32),
            attempts: 0,
        })
        .await
    }

    pub fn status(&self) -> TelegramConnection {
        if self.verified_at.is_some() {
            TelegramConnection::Connected
        } else if self.code_hash.is_some() {
            TelegramConnection::CodeSent
        } else {
            TelegramConnection::WaitingForStart
        }
    }

    /// Looks for their Start on the bot and, once it's there, sends a new code to that chat.
    /// Returns whether it was found.
    pub async fn send_code(&mut self) -> laravel::Result<bool> {
        let chat = match self.chat_id {
            Some(chat_id) => chat_id,
            None => match telegram::find_start(&self.start_token, &self.username).await? {
                Some(started) => {
                    self.telegram_user_id = Some(started.user_id);
                    self.chat_id = Some(started.chat_id);
                    started.chat_id
                }
                None => return Ok(false),
            },
        };

        let code = format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000);
        let expires_at = (laravel::now() + 10.minutes()).timestamp();
        TelegramAccount::query()
            .filter(TelegramAccount::id.eq(self.id))
            .update()
            .telegram_user_id(self.telegram_user_id)
            .chat_id(self.chat_id)
            .code_hash(Some(hash::make(&code).await?.into_string()))
            .code_expires_at(Some(expires_at))
            .attempts(0)
            .await?;

        telegram::send_message(
            &chat.to_string(),
            None,
            &format!(
                "Your code to connect Telegram: <b>{code}</b>\nIt expires in 10 minutes. If you didn't ask for it, ignore this message."
            ),
        )
        .await?;

        Ok(true)
    }

    /// Checks the code they entered, connecting the account when it's right.
    pub async fn verify(&self, code: &str) -> laravel::Result<Result<(), CodeProblem>> {
        let (Some(code_hash), Some(expires_at)) = (&self.code_hash, &self.code_expires_at) else {
            return Ok(Err(CodeProblem::Expired));
        };
        if self.attempts >= MAX_CODE_ATTEMPTS {
            return Ok(Err(CodeProblem::TooManyAttempts));
        }
        if *expires_at < laravel::now().timestamp() {
            return Ok(Err(CodeProblem::Expired));
        }

        if !hash::check(code.trim(), code_hash).await {
            TelegramAccount::query()
                .filter(TelegramAccount::id.eq(self.id))
                .update()
                .attempts(self.attempts + 1)
                .await?;
            return Ok(Err(CodeProblem::Wrong));
        }

        TelegramAccount::query()
            .filter(TelegramAccount::id.eq(self.id))
            .update()
            .code_hash(None::<String>)
            .code_expires_at(None::<Timestamp>)
            .verified_at(Some(laravel::now().timestamp()))
            .await?;

        Ok(Ok(()))
    }
}

/// A username as Telegram matches them: without the @, ignoring case.
pub fn normalize_username(username: &str) -> String {
    username.trim().trim_start_matches('@').to_lowercase()
}
