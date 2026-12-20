use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::delete;

use super::ConfirmPassword;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_checks::ensure_current_password;
use crate::messages::Message;
use crate::models::User;
use crate::tenancy::CurrentTenant;
use crate::two_factor::{self, Change};

/// Turns two-factor sign-in off, or abandons a setup in progress. Refused (`409`) where they must
/// have it.
#[delete(
    path = "/settings/two-factor",
    group = Web,
    body = ConfirmPassword,
    responses(StatusCode::FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(forbid_impersonation),
    without_middleware(ensure_tenant_membership, ensure_two_factor)
)]
pub async fn handler(
    user: Authenticated<User>,
    tenant: Option<CurrentTenant>,
    inertia: Inertia,
    request: ValidRequest<ConfirmPassword>,
) -> laravel::Result<HttpResponse> {
    ensure_current_password(&user, &request.current_password).await?;
    let was_on = user.has_two_factor();
    if was_on && two_factor::required(&user, tenant.map(|CurrentTenant(tenant)| tenant.id)).await? {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("settings.youNeedTwoFactor"));
    }

    let mut user = (*user).clone();
    two_factor::turn_off(&mut user).await?;

    if !was_on {
        return Ok(inertia.back());
    }

    two_factor::tell(&user, Change::TurnedOff).await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("settings.twoFactorSignInIsOff")))
        .back())
}
