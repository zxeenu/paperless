use crate::http::handlers::dashboard;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::User;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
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

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(dashboard::dashboard_page::handler, ()))
}
