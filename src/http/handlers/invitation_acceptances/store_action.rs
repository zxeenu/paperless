use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use super::open_invitation;
use crate::events::workflows::WorkflowChanged;
use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct AcceptInvitation {
    /// Their name; needed unless the email already has an account.
    #[validate(max_length(255))]
    pub name: Option<String>,
    /// Their password; needed unless the email already has an account.
    #[validate(password, confirmed)]
    #[schemars(with = "Option<String>")]
    pub password: Option<Password>,
}

/// Accepts an invitation: makes the person's account with the name and password they chose, and
/// their membership, then sends them to sign in. An email that already has an account only joins,
/// keeping its name and password.
#[post(
    path = "/invitations/{token}",
    group = Web,
    body = AcceptInvitation,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(Params(token): Params<String>, form: ValidRequest<AcceptInvitation>) -> laravel::Result<Redirect> {
    rate_limit::attempt(&format!("invitation:{}", form.request().ip()), Limit::per_minute(10)).await??;

    let refused = || {
        let mut errors = InvalidInput::new();
        errors.add(
            "invitation",
            "This invitation can't be used. Ask whoever invited you to send a new one.",
        );
        Err(errors.into())
    };
    let Some(invitation) = open_invitation(&token).await? else {
        return refused();
    };

    let has_account = User::query().filter(User::email.eq(&invitation.email)).exists().await?;
    let name = form.name.as_deref().map(str::trim).unwrap_or_default();
    if !has_account && (name.is_empty() || form.password.is_none()) {
        let mut errors = InvalidInput::new();
        if name.is_empty() {
            errors.add("name", "Enter your name.");
        }
        if form.password.is_none() {
            errors.add("password", "Choose a password.");
        }
        return Err(errors.into());
    }

    let new_account = form
        .password
        .as_ref()
        .filter(|_| !has_account)
        .map(|password| (name, password));
    let Some(user) = invitation.accept(new_account).await? else {
        return refused();
    };
    WorkflowChanged::announce_for_signatory(invitation.tenant_id, user.id).await;

    let status = if has_account {
        "You've joined. Sign in with your account as usual."
    } else {
        "Your account is ready. Sign in with your email and the password you chose."
    };

    Ok(redirect!(login_page::handler).with("status", status))
}
