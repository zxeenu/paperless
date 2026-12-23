use laravel::auth::Passwords;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::public::forgot_password_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::password_resets::send_reset_link;
use crate::models::User;
use crate::tenancy::{CurrentTenant, may_reset_password_at};

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

/// Emails a reset link to someone who belongs or is invited at this domain, so a link is only ever sent to,
/// and opens at, a domain where the account does.
#[post(
    path = "/forgot-password",
    group = Web,
    body = ForgotPassword,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(
    passwords: Passwords<User>,
    tenant: Option<CurrentTenant>,
    form: ValidRequest<ForgotPassword>,
) -> laravel::Result<Redirect> {
    let request = form.request();
    let host = request.host();

    rate_limit::attempt(&format!("forgot-password:{}", request.ip()), Limit::per_minute(5)).await??;

    let user = User::query().filter(User::email.eq(&form.email)).first().await?;
    if let Some(user) = user
        && !user.is_disabled()
        && may_reset_password_at(&user, tenant.as_ref().map(|CurrentTenant(tenant)| tenant), &host).await?
    {
        send_reset_link(&passwords, &user, &request.url(), &host).await?;
    }

    // The same answer either way, so this page doesn't reveal who has an account here...
    Ok(redirect!(forgot_password_page::handler).with("status", crate::tr!("auth.resetLinkOnItsWay")))
}
