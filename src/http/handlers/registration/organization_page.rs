use std::collections::BTreeMap;

use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use super::organization_store_action::DHIVEHI;
use super::{pending, verification_page};
use crate::config::domains::Domains;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{AliasField, Language};

#[derive(Serialize, schemars::JsonSchema)]
pub struct RegistrationOrganizationProps {
    /// The domain organizations get a subdomain of, such as `paperless.example.com`.
    pub platform_domain: String,
    /// Dhivehi, offered to work in from the start, while the platform has it turned on.
    pub dhivehi: Option<AliasField>,
}

/// The last step of signing up: the organization, whose name becomes its subdomain.
#[get(
    path = "/register/organization",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = RegistrationOrganizationProps
)]
pub async fn handler(session: Session) -> laravel::Result<Response> {
    let pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    if !pending.verified {
        return Ok(redirect!(verification_page::handler).into_response());
    }

    Ok(inertia::render(
        "Registration/Organization",
        RegistrationOrganizationProps {
            platform_domain: laravel::config().section::<Domains>().platform.to_lowercase(),
            dhivehi: AliasField::list(
                &Language::query()
                    .filter(Language::code.eq(DHIVEHI) & Language::enabled.eq(true))
                    .get()
                    .await?,
                &BTreeMap::new(),
            )
            .into_iter()
            .next(),
        },
    )
    .into_response())
}
