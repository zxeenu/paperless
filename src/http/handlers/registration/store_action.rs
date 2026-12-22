use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::verification_page;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::User;
use crate::registration::{PendingRegistration, SESSION_KEY};

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct StoreRegistration {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    #[schemars(with = "String")]
    pub password: Password,
}

/// Starts a sign-up and emails a code to prove the address. Nothing is saved until the
/// organization is created, so an abandoned sign-up doesn't hold on to the address.
#[post(
    path = "/register",
    group = Web,
    body = StoreRegistration,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(session: Session, form: ValidRequest<StoreRegistration>) -> laravel::Result<Redirect> {
    let pending = PendingRegistration::start(
        form.name.trim().to_string(),
        form.email.trim().to_string(),
        &form.password,
    )
    .await?;
    session.put(SESSION_KEY, &pending);

    Ok(redirect!(verification_page::handler))
}
