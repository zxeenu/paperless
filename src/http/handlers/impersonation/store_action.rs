use laravel::auth::{Auth, Authenticated};
use laravel::prelude::*;
use laravel::routing::Bound;
use route_macros::post;

use crate::impersonation::IMPERSONATOR_SESSION_KEY;
use crate::models::{TenantUser, User};
use crate::tenancy::current_tenant_id;

/// Signs in as another member of the organization, remembering who to switch back to.
///
/// Open to every member for now; who may impersonate whom comes with authorization.
#[post(path = "/users/{user}/impersonation", group = Web, responses(302, 404, 409))]
pub async fn handler(
    auth: Auth<User>,
    actor: Authenticated<User>,
    session: Session,
    Bound(target): Bound<User>,
) -> laravel::Result<Redirect> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(500))?;

    let member = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(target.id))
        .exists()
        .await?;

    if !member {
        laravel::abort!(404);
    }

    if target.id == actor.id {
        laravel::abort!(409, "You can't impersonate yourself.");
    }

    // Chained impersonation would lose track of who is really signed in.
    if session.has(IMPERSONATOR_SESSION_KEY) {
        laravel::abort!(409, "Stop impersonating before impersonating someone else.");
    }

    tracing::info!(impersonator_id = %actor.id, user_id = %target.id, %tenant_id, "Impersonation started");

    // Logging in regenerates the session ID but keeps its data, so the key survives.
    session.put(IMPERSONATOR_SESSION_KEY, actor.id);
    auth.login(&target).await?;

    Ok(Redirect::to("/"))
}
