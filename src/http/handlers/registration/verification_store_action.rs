use laravel::hash::{self, PasswordHash};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use super::{organization_page, pending};
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::registration::{MAX_ATTEMPTS, SESSION_KEY};

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct VerifyRegistration {
    #[validate(required, max_length(16))]
    pub code: String,
}

/// Checks the emailed code. After too many wrong codes, a new one has to be sent.
#[post(
    path = "/register/verify",
    group = Web,
    body = VerifyRegistration,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(session: Session, form: ValidRequest<VerifyRegistration>) -> laravel::Result<Redirect> {
    let mut pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect),
    };

    if pending.verified {
        return Ok(redirect!(organization_page::handler));
    }

    let problem = if pending.attempts >= MAX_ATTEMPTS {
        Some("Too many wrong codes. Send a new one.")
    } else if pending.code_has_expired() {
        Some("This code has expired. Send a new one.")
    } else {
        let code: String = form.code.chars().filter(char::is_ascii_digit).collect();
        let hash = PasswordHash::from(pending.code_hash.as_str());

        (!hash::check(&code, &hash).await).then_some("That code isn't right. Check the email and try again.")
    };

    if let Some(problem) = problem {
        pending.attempts = pending.attempts.saturating_add(1);
        session.put(SESSION_KEY, &pending);

        let mut errors = InvalidInput::new();
        errors.add("code", problem);
        return Err(errors.into());
    }

    pending.verified = true;
    session.put(SESSION_KEY, &pending);

    Ok(redirect!(organization_page::handler))
}
