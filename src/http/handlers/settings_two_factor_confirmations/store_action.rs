use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::http::handlers::settings_two_factor::RECOVERY_CODES;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::User;
use crate::two_factor::{self, Change};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct ConfirmTwoFactor {
    /// The code the authenticator app shows now.
    #[validate(required, max_length(16))]
    pub code: String,
}

/// Turns two-factor sign-in on once the app shows a matching code, and flashes the recovery
/// codes, shown once.
#[post(
    path = "/settings/two-factor/confirmation",
    group = Web,
    body = ConfirmTwoFactor,
    responses(StatusCode::FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    without_middleware(ensure_tenant_membership, ensure_two_factor)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<ConfirmTwoFactor>,
) -> laravel::Result<HttpResponse> {
    if user.has_two_factor() || user.two_factor_secret.is_none() {
        laravel::abort!(StatusCode::CONFLICT, "Start setting up two-factor sign-in first.");
    }

    let Some(step) = two_factor::check_setup_code(&user, &request.code)? else {
        let mut errors = InvalidInput::new();
        errors.add(
            "code",
            "That code doesn't match. Check that your phone's clock is right, and enter the newest code.",
        );
        return Err(errors.into());
    };

    let mut user = (*user).clone();
    let codes = two_factor::confirm(&mut user, step).await?;
    two_factor::tell(&user, Change::TurnedOn).await?;

    Ok(inertia
        .flash(RECOVERY_CODES, codes)
        .flash("message", Message::info("Two-factor sign-in is on."))
        .back())
}
