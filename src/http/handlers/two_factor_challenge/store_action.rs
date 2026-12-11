use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::handlers::public::login_action::home;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::messages::Message;
use crate::models::User;
use crate::two_factor::{self, Change};

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct TwoFactorChallenge {
    /// The six digits from the authenticator app.
    #[validate(max_length(16))]
    pub code: Option<String>,
    /// One of their recovery codes, instead of a code from the app.
    #[validate(max_length(32))]
    pub recovery_code: Option<String>,
}

/// Checks the code and signs the person in.
#[post(
    path = "/two-factor-challenge",
    group = Web,
    body = TwoFactorChallenge,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership, ensure_two_factor)
)]
pub async fn handler(
    auth: Auth<User>,
    session: Session,
    request: ValidRequest<TwoFactorChallenge>,
) -> laravel::Result<Redirect> {
    let Some((mut user, remember)) = two_factor::pending(&session).await? else {
        return Ok(Redirect::to("/login").with("status", "That took too long. Sign in again."));
    };

    // Per person, so guessing the six digits from several places doesn't get more tries.
    let limit = Limit::per_minute(5);
    let key = format!("two-factor:{}", user.id);
    rate_limit::check(&key, limit).await??;

    let recovery = request.recovery_code.as_deref().filter(|code| !code.trim().is_empty());
    let accepted = match (recovery, request.code.as_deref()) {
        (Some(code), _) => two_factor::use_recovery_code(&mut user, code).await?,
        (None, Some(code)) => two_factor::use_code(&mut user, code).await?,
        (None, None) => false,
    };

    if !accepted {
        rate_limit::hit(&key, limit).await?;

        let mut errors = InvalidInput::new();
        match recovery {
            Some(_) => errors.add("recovery_code", "That recovery code isn't right, or was already used."),
            None => errors.add(
                "code",
                "That code isn't right. Check your authenticator app and try again.",
            ),
        };
        return Err(errors.into());
    }

    rate_limit::clear(&key).await?;
    two_factor::end_challenge(&session);

    // Disabled while they were finding their code.
    if user.is_disabled() {
        return Ok(Redirect::to("/login").with("status", "This account has been disabled."));
    }

    auth.login(&user).remember(remember).await?;

    if recovery.is_some() {
        two_factor::tell(
            &user,
            Change::RecoveryCodeUsed {
                left: two_factor::recovery_codes_left(&user),
            },
        )
        .await?;
    }

    if let Some(warning) = two_factor::few_recovery_codes_warning(&user) {
        laravel::inertia::flash("message", Message::warning(warning))?;
    }

    home(&user, &request.request().host()).await
}
