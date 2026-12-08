use laravel::inertia::{self, Page};
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::registration::{PendingRegistration, SESSION_KEY};

#[derive(Serialize, schemars::JsonSchema)]
pub struct RegistrationAccountProps {
    /// From a sign-up already started in this session, so going back keeps what was typed.
    pub name: Option<String>,
    pub email: Option<String>,
}

/// The first step of signing up: who you are.
#[get(
    path = "/register",
    group = Web,
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = RegistrationAccountProps
)]
pub async fn handler(session: Session) -> laravel::Result<Page> {
    let pending = session.get::<PendingRegistration>(SESSION_KEY);

    Ok(inertia::render(
        "Registration/Account",
        RegistrationAccountProps {
            name: pending.as_ref().map(|pending| pending.name.clone()),
            email: pending.map(|pending| pending.email),
        },
    ))
}
