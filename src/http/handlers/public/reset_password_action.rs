use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{User, UserLog};
use crate::tenancy::may_reset_password_at;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    #[schemars(with = "String")]
    password: Password,
}

/// Saves a new password from a reset link, which signs the user out everywhere. A link only works
/// at a domain where its account belongs or is invited, like the domain it was sent to.
#[post(
    path = "/reset-password",
    group = Web,
    body = ResetPassword,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(passwords: Passwords<User>, form: ValidRequest<ResetPassword>) -> laravel::Result<Redirect> {
    let user = User::query().filter(User::email.eq(&form.email)).first().await?;
    let usable_here = match &user {
        Some(user) => may_reset_password_at(user, &form.request().host()).await?,
        None => false,
    };

    if !usable_here {
        let mut errors = InvalidInput::new();
        errors.add("email", crate::tr!("auth.thisPasswordResetToken"));
        return Err(errors.into());
    }

    passwords.reset(&form.email, &form.token, &form.password).await?;
    if let Some(user) = &user {
        UserLog::record(user.id, None, Some(user.id), "password.reset", None).await?;
    }

    Ok(redirect!(login_page::handler).with("status", crate::tr!("auth.passwordReset")))
}
