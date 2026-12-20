use laravel::inertia::Page;
use laravel::prelude::*;
use route_macros::get;

use super::{RegistrationStep, page};
use crate::http::handlers::public::landing_page::LandingPageProps;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::registration::{PendingRegistration, SESSION_KEY};

/// The first step of signing up: who you are.
#[get(
    path = "/register",
    group = Web,
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LandingPageProps
)]
pub async fn handler(session: Session, request: Request) -> laravel::Result<Page> {
    let pending = session.get::<PendingRegistration>(SESSION_KEY);

    page(
        &request,
        RegistrationStep::Account {
            name: pending.as_ref().map(|pending| pending.name.clone()),
            email: pending.map(|pending| pending.email),
        },
    )
    .await
}
