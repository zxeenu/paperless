use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::User;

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

/// Saves a new password from a reset link, which signs the user out everywhere.
#[post(
    path = "/reset-password",
    group = Web,
    body = ResetPassword,
    responses(302, 422),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(passwords: Passwords<User>, form: ValidRequest<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(login_page::handler).with("status", "Your password has been reset. Sign in with it."))
}
