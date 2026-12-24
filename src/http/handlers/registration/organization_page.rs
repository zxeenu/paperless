use std::collections::BTreeMap;

use laravel::prelude::*;
use route_macros::get;

use super::organization_store_action::DHIVEHI;
use super::{RegistrationStep, page, pending, verification_page};
use crate::config::domains::Domains;
use crate::http::handlers::legal_documents::LegalAgreement;
use crate::http::handlers::public::landing_page::LandingPageProps;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::legal::{LegalDocumentKind, LegalLibrary};
use crate::models::{AliasField, Language};

/// The last step of signing up: the organization, whose name becomes its subdomain.
#[get(
    path = "/register/organization",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LandingPageProps
)]
pub async fn handler(session: Session, library: Inject<LegalLibrary>, request: Request) -> laravel::Result<Response> {
    let pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    if !pending.verified {
        return Ok(redirect!(verification_page::handler).into_response());
    }

    let dhivehi = Language::query()
        .filter(Language::code.eq(DHIVEHI) & Language::enabled.eq(true))
        .get()
        .await?;

    let step = RegistrationStep::Organization {
        platform_domain: laravel::config().section::<Domains>().platform.to_lowercase(),
        dhivehi: AliasField::list(&dhivehi, &BTreeMap::new()).into_iter().next(),
        agreements: library
            .in_force_among(&LegalDocumentKind::ALL)
            .iter()
            .map(LegalAgreement::of)
            .collect(),
    };
    Ok(page(&request, step).await?.into_response())
}
