use crate::http::handlers::two_factor_challenge;
use crate::http::handlers::{dashboard, platform};
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{Tenant, TenantUser, User};
use crate::tenancy::may_sign_in_at;
use crate::two_factor;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::InvalidInput;
use laravel::validation::ValidRequest;
use route_macros::post;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,

    #[validate(required)]
    #[schemars(with = "String")]
    password: Password,

    #[serde(default)]
    remember: bool,
}

#[post(
    path = "/login",
    group = Web,
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    body = Login,
)]
pub async fn handler(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let email = login.email.to_lowercase();
    let ip = login.request().ip();

    let limit = Limit::per_minute(5);
    let key = format!("login:{email}|{ip}");
    rate_limit::check(&key, limit).await??;

    // One address trying a common password on many accounts. Never cleared, or signing in to an
    // account of their own would give them more tries.
    let ip_limit = Limit::per(30, 10.minutes());
    let ip_key = format!("login-ip:{ip}");
    rate_limit::check(&ip_key, ip_limit).await??;

    // Many addresses trying one account. Counted before the password is checked, so requests sent
    // at once don't all get in under the limit.
    let account_key = account_key(&email);
    rate_limit::attempt(&account_key, account_limit()).await??;

    // Checked without signing in, so someone with two-factor isn't signed in until their code.
    let user = match auth.validate(&login.email, &login.password).await? {
        // Same answer as a wrong password for an account in another organization, so this page
        // doesn't reveal accounts elsewhere.
        Some(user) if may_sign_in_at(&user, &login.request().host()).await? => user,
        _ => {
            rate_limit::hit(&key, limit).await?;
            rate_limit::hit(&ip_key, ip_limit).await?;

            let mut errors = InvalidInput::new();
            errors.add("email", crate::tr!("auth.theseCredentialsDoNot"));
            return Err(errors.into());
        }
    };

    rate_limit::clear(&key).await?;
    rate_limit::clear(&account_key).await?;

    if user.is_disabled() {
        let mut errors = InvalidInput::new();
        errors.add("email", crate::tr!("auth.thisAccountHasBeen"));
        return Err(errors.into());
    }

    if user.has_two_factor() {
        two_factor::start_challenge(&session, &user, login.remember);
        return Ok(Redirect::to(two_factor_challenge::create_page::path()));
    }

    auth.login(&user).remember(login.remember).await?;

    home(&user, &login.request().host()).await
}

/// What tries at an account's password are counted under, wherever they come from.
pub fn account_key(email: &str) -> String {
    format!("login-account:{email}")
}

pub fn account_limit() -> Limit {
    Limit::per_hour(20)
}

/// Where someone goes once signed in: the page they were trying to reach, or else their home.
/// A platform admin goes to the platform pages unless they're a member of the organization at
/// this host (one can share the platform domain); its pages would refuse them.
pub async fn home(user: &User, host: &str) -> laravel::Result<Redirect> {
    if user.is_platform_admin() {
        let member_here = match Tenant::for_host(host).await? {
            Some(tenant) => TenantUser::is_member(tenant.id, user.id).await?,
            None => false,
        };
        if !member_here {
            return Ok(Redirect::intended(platform::users::index_page::handler, ()));
        }
    }

    Ok(Redirect::intended(dashboard::dashboard_page::handler, ()))
}
