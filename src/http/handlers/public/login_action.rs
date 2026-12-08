use crate::config::domains::Domains;
use crate::http::handlers::{dashboard, platform};
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{Tenant, TenantUser, User};
use crate::tenancy::is_platform_only;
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
    responses(302, 422, 429),
    body = Login,
)]
pub async fn handler(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email.to_lowercase(), login.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth
        .attempt(&login.email, &login.password)
        .remember(login.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    let Some(user) = auth.user().await? else {
        laravel::abort!(401);
    };

    // Same answer as a wrong password, so this page doesn't reveal accounts in other
    // organizations.
    if !may_sign_in_at(&user, &login.request().host()).await? {
        auth.logout().await?;
        rate_limit::hit(&key, limit).await?;

        let mut errors = InvalidInput::new();
        errors.add("email", "These credentials do not match our records.");
        return Err(errors.into());
    }

    rate_limit::clear(&key).await?;

    if user.is_disabled() {
        auth.logout().await?;

        let mut errors = InvalidInput::new();
        errors.add("email", "This account has been disabled.");
        return Err(errors.into());
    }

    if user.is_platform_admin() && is_platform_only(&login.request().host()).await? {
        return Ok(Redirect::intended(platform::users::index_page::handler, ()));
    }

    Ok(Redirect::intended(dashboard::dashboard_page::handler, ()))
}

/// Members sign in at their organization's domain, and platform admins at the platform domain.
async fn may_sign_in_at(user: &User, host: &str) -> laravel::Result<bool> {
    if user.is_platform_admin() && host.eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform) {
        return Ok(true);
    }

    match Tenant::for_host(host).await? {
        Some(tenant) => TenantUser::is_member(tenant.id, user.id).await,
        None => Ok(false),
    }
}
