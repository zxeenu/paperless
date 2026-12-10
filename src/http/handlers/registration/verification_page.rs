use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use super::{organization_page, pending};
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

#[derive(Serialize, schemars::JsonSchema)]
pub struct RegistrationVerifyProps {
    /// Where the code was sent.
    pub email: String,
}

/// The second step of signing up: the code emailed to prove the address.
#[get(
    path = "/register/verify",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = RegistrationVerifyProps
)]
pub async fn handler(session: Session) -> laravel::Result<Response> {
    let pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    if pending.verified {
        return Ok(redirect!(organization_page::handler).into_response());
    }

    Ok(inertia::render("Registration/Verify", RegistrationVerifyProps { email: pending.email }).into_response())
}
