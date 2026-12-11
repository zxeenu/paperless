//! Where the current request came from, kept in its context so anything it records, and jobs it
//! dispatches, can say so. Set by [`crate::http::middleware::remember_origin`].

use laravel::context;
use serde::{Deserialize, Serialize};

const CONTEXT_KEY: &str = "origin";

/// A request's IP address (behind trusted proxies, the client's) and browser.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Origin {
    pub ip_address: String,
    pub user_agent: Option<String>,
}

/// Where the current request, or the one that dispatched the current job, came from.
pub fn current_origin() -> Option<Origin> {
    context::get_hidden(CONTEXT_KEY)
}

pub fn set_current_origin(origin: Origin) {
    context::add_hidden(CONTEXT_KEY, origin);
}
