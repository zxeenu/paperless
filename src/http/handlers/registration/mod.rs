//! Self-service sign-up on the platform domain; see [`crate::registration`].

pub mod code_store_action;
pub mod create_page;
pub mod handoff_page;
pub mod organization_page;
pub mod organization_store_action;
pub mod store_action;
pub mod subdomain_query;
pub mod verification_page;
pub mod verification_store_action;

use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::legal_documents::LegalAgreement;
use crate::http::handlers::public::landing_page::{self, LandingPageProps};
use crate::models::AliasField;
use crate::registration::{PendingRegistration, SESSION_KEY};

/// A step of signing up, with what its form needs.
#[derive(Serialize, schemars::JsonSchema)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum RegistrationStep {
    /// Who you are, from a sign-up already started in this session, so going back keeps what was typed.
    Account {
        name: Option<String>,
        email: Option<String>,
    },
    /// The code proving the address it was sent to.
    Verify { email: String },
    Organization {
        /// The domain organizations get a subdomain of, such as `paperless.example.com`.
        platform_domain: String,
        /// Dhivehi, offered to work in from the start, while the platform has it turned on.
        dhivehi: Option<AliasField>,
        /// The versions in force the new admin agrees to, for themselves and the organization;
        /// empty before any is published.
        agreements: Vec<LegalAgreement>,
    },
}

/// The landing page with a step of signing up open over it.
async fn page(request: &Request, step: RegistrationStep) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Landing",
        LandingPageProps {
            registering: Some(step),
            ..landing_page::props(request).await?
        },
    ))
}

/// The sign-up in progress, or a redirect to its first step.
fn pending(session: &Session) -> Result<PendingRegistration, Redirect> {
    session
        .get::<PendingRegistration>(SESSION_KEY)
        .ok_or_else(|| redirect!(create_page::handler))
}
