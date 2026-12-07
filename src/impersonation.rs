use laravel::context;
use laravel::db::sqlx::types::uuid;

/// The session key holding the real user's ID while they act as someone else.
pub const IMPERSONATOR_SESSION_KEY: &str = "impersonator_id";

const CONTEXT_KEY: &str = "impersonator_id";

/// The real user behind the current request, or the job it dispatched, while they impersonate.
pub fn current_impersonator_id() -> Option<uuid::Uuid> {
    context::get_hidden(CONTEXT_KEY)
}

pub fn set_current_impersonator_id(impersonator_id: uuid::Uuid) {
    context::add_hidden(CONTEXT_KEY, impersonator_id);
}
