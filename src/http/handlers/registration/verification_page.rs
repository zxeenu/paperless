use laravel::prelude::*;
use route_macros::get;

use super::{RegistrationStep, organization_page, page, pending};
use crate::http::handlers::public::landing_page::LandingPageProps;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

/// The second step of signing up: the code emailed to prove the address.
#[get(
    path = "/register/verification",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LandingPageProps
)]
pub async fn handler(session: Session, request: Request) -> laravel::Result<Response> {
    let pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    if pending.verified {
        return Ok(redirect!(organization_page::handler).into_response());
    }

    let step = RegistrationStep::Verify { email: pending.email };
    Ok(page(&request, step).await?.into_response())
}
