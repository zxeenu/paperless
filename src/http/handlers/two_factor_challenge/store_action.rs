use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::handlers::public::login_action::home;
use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::messages::Message;
use crate::models::User;
use crate::tenancy::CurrentTenant;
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
    tenant: Option<CurrentTenant>,
    request: ValidRequest<TwoFactorChallenge>,
) -> laravel::Result<Redirect> {
    let Some((mut user, remember)) = two_factor::pending(&session).await? else {
        return Ok(Redirect::to(login_page::path()).with("status", crate::tr!("auth.thatTookTooLong")));
    };

    // Per person, so guessing the six digits from several places doesn't get more tries, and hourly
    // too, so it can't go on for weeks. Counted before the code is checked, so requests sent at once
    // don't all get in under the limit.
    let minute_key = format!("two-factor:{}", user.id);
    let hour_key = format!("two-factor-hour:{}", user.id);
    rate_limit::attempt(&minute_key, Limit::per_minute(5)).await??;
    let hourly = rate_limit::attempt(&hour_key, Limit::per_hour(10)).await??;

    let recovery = request.recovery_code.as_deref().filter(|code| !code.trim().is_empty());
    let accepted = match (recovery, request.code.as_deref()) {
        (Some(code), _) => two_factor::use_recovery_code(&mut user, code).await?,
        (None, Some(code)) => two_factor::use_code(&mut user, code).await?,
        (None, None) => false,
    };

    if !accepted {
        // They have the password, so the person should know, but once a day is enough.
        if hourly.remaining() == 0
            && rate_limit::attempt(&format!("two-factor-wrong-codes:{}", user.id), Limit::per_day(1))
                .await?
                .is_ok()
        {
            two_factor::tell(&user, Change::WrongCodes).await?;
        }

        let mut errors = InvalidInput::new();
        match recovery {
            Some(_) => errors.add("recovery_code", crate::tr!("auth.thatRecoveryCodeIsnt")),
            None => errors.add("code", crate::tr!("auth.thatCodeIsntRight")),
        };
        return Err(errors.into());
    }

    rate_limit::clear(&minute_key).await?;
    rate_limit::clear(&hour_key).await?;
    two_factor::end_challenge(&session);

    // Disabled while they were finding their code.
    if user.is_disabled() {
        return Ok(Redirect::to(login_page::path()).with("status", crate::tr!("auth.accountDisabled")));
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

    home(&user, tenant.as_ref().map(|CurrentTenant(tenant)| tenant)).await
}
