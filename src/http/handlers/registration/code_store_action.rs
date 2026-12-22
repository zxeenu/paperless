use laravel::inertia::Inertia;
use laravel::prelude::*;
use route_macros::post;

use super::pending;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::messages::Message;
use crate::registration::SESSION_KEY;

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

    pending.renew_code().await?;
    session.put(SESSION_KEY, &pending);

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("auth.aNewCodeIs", email = pending.email)),
        )
        .back()
        .into_response())
}
