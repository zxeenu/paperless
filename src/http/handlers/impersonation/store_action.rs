use laravel::auth::{Auth, Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::prelude::*;
use laravel::routing::Bound;
use route_macros::post;

use crate::http::handlers::public::landing_page;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::impersonation::IMPERSONATOR_SESSION_KEY;
use crate::models::{TenantUser, User, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Signs in as another member of the organization, remembering who to switch back to.
#[post(
    path = "/users/{user}/impersonation",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    auth: Auth<User>,
    actor: Authenticated<User>,
    session: Session,
    Bound(target): Bound<User>,
) -> laravel::Result<Redirect> {
    actor.authorize(UserPolicy::impersonate, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    let member = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(target.id))
        .exists()
        .await?;

    if !member {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    if target.id == actor.id {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("users.youCantImpersonateYourself"));
    }
    if target.is_disabled() {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("users.thisUserIsDisabled"));
    }
    actor.authorize(UserPolicy::impersonate_member, &target).await?;

    // Without `forbid_impersonation`, impersonating from within an impersonation keeps the
    // original user, so switching back still returns to them.
    let impersonator_id = session.get::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY).unwrap_or(actor.id);

    tracing::info!(%impersonator_id, user_id = %target.id, %tenant_id, "Impersonation started");

    // Logging in regenerates the session ID but keeps its data, so the key survives.
    session.put(IMPERSONATOR_SESSION_KEY, impersonator_id);
    auth.login(&target).await?;

    Ok(Redirect::to(landing_page::path()))
}
