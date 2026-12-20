use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::http::handlers::settings_two_factor::{ConfirmPassword, RECOVERY_CODES};
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::User;
use crate::two_factor::{self, Change};

/// Makes new recovery codes, voiding the old ones, and flashes them, shown once.
#[post(
    path = "/settings/two-factor/recovery-codes",
    group = Web,
    body = ConfirmPassword,
    responses(StatusCode::FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    without_middleware(ensure_tenant_membership, ensure_two_factor)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    _request: ValidRequest<ConfirmPassword>,
) -> laravel::Result<HttpResponse> {
    if !user.has_two_factor() {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("settings.turnTwoFactorSign"));
    }

    let (codes, hashed) = two_factor::new_recovery_codes();
    let mut user = (*user).clone();
    user.update().two_factor_recovery_codes(Some(hashed)).await?;
    two_factor::tell(&user, Change::NewRecoveryCodes).await?;

    Ok(inertia.flash(RECOVERY_CODES, codes).back())
}
