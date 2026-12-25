//! Ending an organization's term early, to try renewals out locally.

pub mod store_action;

use laravel::config::app::Environment;

/// Whether terms may be ended early here: locally and in tests, never on a real server.
pub fn allowed() -> bool {
    matches!(laravel::config().app.env, Environment::Local | Environment::Testing)
}
