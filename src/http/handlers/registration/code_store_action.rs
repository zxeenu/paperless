use laravel::inertia::Inertia;
use laravel::mail;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use route_macros::post;

use super::pending;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::messages::Message;
use crate::registration::{RegistrationCodeEmail, SESSION_KEY};

/// Emails a new code for the sign-up in progress, replacing the last one.
#[post(
    path = "/register/code",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::TOO_MANY_REQUESTS),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(session: Session, inertia: Inertia) -> laravel::Result<Response> {
    let mut pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    rate_limit::attempt(&format!("registration-code:{}", pending.email), Limit::per_minute(3)).await??;

    let code = pending.renew_code().await?;
    mail::to(pending.email.as_str())
        .queue(RegistrationCodeEmail {
            name: pending.name.clone(),
            code,
        })
        .await?;
    session.put(SESSION_KEY, &pending);

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("A new code is on its way to {}.", pending.email)),
        )
        .back()
        .into_response())
}
