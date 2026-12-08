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

use laravel::prelude::*;

use crate::registration::{PendingRegistration, SESSION_KEY};

/// The sign-up in progress, or a redirect to its first step.
fn pending(session: &Session) -> Result<PendingRegistration, Redirect> {
    session
        .get::<PendingRegistration>(SESSION_KEY)
        .ok_or_else(|| redirect!(create_page::handler))
}
