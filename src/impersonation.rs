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

/// The session key holding where to send a platform admin when they stop impersonating someone in
/// a tenant they don't belong to.
pub const RETURN_URL_SESSION_KEY: &str = "impersonation_return_url";

/// A platform admin's pending impersonation, carried from the platform domain to a tenant domain
/// by a single-use link.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Handoff {
    pub impersonator_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub return_url: String,
}

fn handoff_key(token: &str) -> String {
    format!("impersonation-handoff:{token}")
}

/// Stores the handoff for a minute and returns the token that redeems it.
pub async fn issue_handoff(handoff: &Handoff) -> laravel::Result<String> {
    use laravel::time::ToSpan;

    let token = laravel::str::random(48);
    laravel::cache::put(&handoff_key(&token), handoff, 1.minute()).await?;

    Ok(token)
}

/// Takes the handoff, so its link works once.
pub async fn redeem_handoff(token: &str) -> laravel::Result<Option<Handoff>> {
    laravel::cache::pull(&handoff_key(token)).await
}
