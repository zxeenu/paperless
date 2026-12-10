use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::post;

use super::ConfirmPassword;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::models::User;
use crate::two_factor;

/// Starts setting up two-factor sign-in: a new secret for the authenticator app. It's off until
/// a first code confirms it. Starting again replaces a secret that was never confirmed.
#[post(
    path = "/settings/two-factor",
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
    if user.has_two_factor() {
        laravel::abort!(StatusCode::CONFLICT, "Two-factor sign-in is already on.");
    }
    if two_factor::is_exempt(&user).await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            "This account is shared, so the platform exempts it from two-factor sign-in, and it can't be set up on it."
        );
    }

    let mut user = (*user).clone();
    user.update().two_factor_secret(Some(two_factor::new_secret())).await?;

    Ok(inertia.back())
}
