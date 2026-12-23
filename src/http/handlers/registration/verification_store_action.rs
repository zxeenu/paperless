use laravel::hash::{self, PasswordHash};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use route_macros::post;

use super::{organization_page, pending};
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::registration::SESSION_KEY;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct VerifyRegistration {
    #[validate(required, max_length(16))]
    pub code: String,
}

/// Checks the emailed code. After too many wrong codes, a new one has to be sent.
#[post(
    path = "/register/verification",
    group = Web,
    body = VerifyRegistration,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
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

    let problem = if pending.code_has_expired() {
        Some(crate::tr!("registration.codeHasExpired"))
    } else if !pending.may_try_code().await? {
        Some(crate::tr!("registration.tooManyWrongCodes"))
    } else {
        let code: String = form.code.chars().filter(char::is_ascii_digit).collect();
        let hash = PasswordHash::from(pending.code_hash.as_str());

        (!hash::check(&code, &hash).await).then(|| crate::tr!("registration.codeIsntRight"))
    };

    if let Some(problem) = problem {
        invalid!("code" => problem);
    }

    pending.verified = true;
    session.put(SESSION_KEY, &pending);

    Ok(redirect!(organization_page::handler))
}
