use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::put;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_checks::ensure_current_password;
use crate::messages::Message;
use crate::models::{User, UserLog};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdatePasswordRequest {
    #[validate(required)]
    #[schemars(with = "String")]
    pub current_password: Password,
    #[validate(required, password, confirmed)]
    #[schemars(with = "String")]
    pub password: Password,
}

/// Changes the signed-in person's password. This device stays signed in; every other session
/// and "remember me" cookie is signed out.
#[put(
    path = "/settings/password",
    group = Web,
    body = UpdatePasswordRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    auth: Auth<User>,
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<UpdatePasswordRequest>,
) -> laravel::Result<HttpResponse> {
    ensure_current_password(&user, &request.current_password).await?;
    auth.update_password(&request.password).await?;
    UserLog::record(user.id, None, Some(user.id), "password.changed", None).await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("settings.yourPasswordIsChanged")))
        .back())
}
