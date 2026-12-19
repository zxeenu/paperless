use laravel::config::Section;
use laravel::mail;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use route_macros::post;

use super::{SignInPage, SignInPagesEmail, create_page};
use crate::config::domains::Domains;
use crate::http::cross_domain::url_on;
use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::User;
use crate::tenancy::sign_in_organizations;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct FindOrganization {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

/// Emails the sign-in pages of the organizations an address belongs to, in one email.
#[post(
    path = "/find-organization",
    group = Web,
    body = FindOrganization,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(domains: Section<Domains>, form: ValidRequest<FindOrganization>) -> laravel::Result<Redirect> {
    let request = form.request();
    if !request.host().eq_ignore_ascii_case(&domains.platform) {
        return Ok(Redirect::to(login_page::path()));
    }

    rate_limit::attempt(&format!("find-organization:{}", request.ip()), Limit::per_minute(5)).await??;

    // Past this, nothing is sent but the answer is the same, so asking over and over can't fill
    // someone's inbox, and doesn't tell anyone whether the address has an account.
    let minute_key = format!("find-organization-email:{}", form.email);
    let hour_key = format!("find-organization-email-hour:{}", form.email);
    if rate_limit::attempt(&minute_key, Limit::per_minute(1)).await?.is_ok()
        && rate_limit::attempt(&hour_key, Limit::per_hour(5)).await?.is_ok()
        && let Some(user) = User::query().filter(User::email.eq(&form.email)).first().await?
        && !user.is_disabled()
    {
        let pages: Vec<SignInPage> = sign_in_organizations(&user)
            .await?
            .into_iter()
            .map(|tenant| SignInPage {
                url: url_on(&request.url(), &tenant.domain, &login_page::path()),
                name: tenant.name,
            })
            .collect();

        if !pages.is_empty() {
            mail::to(&user)
                .queue(SignInPagesEmail {
                    name: user.name.clone(),
                    pages,
                })
                .await?;
        }
    }

    Ok(redirect!(create_page::handler).with(
        "status",
        "If that email belongs to an account, a list of where to sign in is on its way.",
    ))
}
