use laravel::context;
use laravel::db::sqlx::types::uuid;
use laravel::http::Request;
use laravel::prelude::Session;

use crate::models::User;

/// The session key holding the real user's ID while they act as someone else.
pub const IMPERSONATOR_SESSION_KEY: &str = "impersonator_id";

/// The session key holding the organization the impersonation was allowed in, the only one its
/// session may be used in (see `confine_impersonation`): what the impersonator may do was
/// compared with the person's permissions there and nowhere else.
pub const IMPERSONATED_TENANT_SESSION_KEY: &str = "impersonated_tenant_id";

/// The real user behind `request`'s session while they impersonate someone.
pub fn impersonator_id(request: &Request) -> Option<uuid::Uuid> {
    request
        .session()
        .ok()
        .and_then(|session| session.get::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY))
}

const CONTEXT_KEY: &str = "impersonator_id";

/// The real user behind the current request, or the job it dispatched, while they impersonate.
pub fn current_impersonator_id() -> Option<uuid::Uuid> {
    context::get_hidden(CONTEXT_KEY)
}

/// The impersonator a log entry being created records, with their account if it still exists:
/// `named`, whom the entry already names (`Some(None)` for nobody), or else the real user behind
/// the current request.
pub async fn impersonator(named: Option<Option<uuid::Uuid>>) -> laravel::Result<Option<(uuid::Uuid, Option<User>)>> {
    let Some(impersonator_id) = named.unwrap_or_else(current_impersonator_id) else {
        return Ok(None);
    };

    Ok(Some((impersonator_id, User::find(impersonator_id).await?)))
}

pub fn set_current_impersonator_id(impersonator_id: uuid::Uuid) {
    context::add_hidden(CONTEXT_KEY, impersonator_id);
}

/// Marks the session as `impersonator_id` acting as someone else in the organization, before the
/// person is signed in.
pub fn begin(session: &Session, impersonator_id: uuid::Uuid, tenant_id: uuid::Uuid) {
    session.put(IMPERSONATOR_SESSION_KEY, impersonator_id);
    session.put(IMPERSONATED_TENANT_SESSION_KEY, tenant_id);
}

/// Ends the session's impersonation, returning the real user, if there was one.
pub fn end(session: &Session) -> Option<uuid::Uuid> {
    session.pull::<uuid::Uuid>(IMPERSONATED_TENANT_SESSION_KEY);
    session.pull::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY)
}

/// Whether the session may be used in the organization, or outside any for `None`: an
/// impersonation only where it was allowed, any other session everywhere.
pub fn reaches(session: &Session, tenant_id: Option<uuid::Uuid>) -> bool {
    !session.has(IMPERSONATOR_SESSION_KEY)
        || (tenant_id.is_some() && session.get::<uuid::Uuid>(IMPERSONATED_TENANT_SESSION_KEY) == tenant_id)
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

const HANDOFF_PREFIX: &str = "impersonation-handoff";

/// Stores the handoff for a minute and returns the token that redeems it.
pub async fn issue_handoff(handoff: &Handoff) -> laravel::Result<String> {
    crate::handoff::issue(HANDOFF_PREFIX, handoff).await
}

/// Takes the handoff, so its link works once.
pub async fn redeem_handoff(token: &str) -> laravel::Result<Option<Handoff>> {
    crate::handoff::redeem(HANDOFF_PREFIX, token).await
}
