use laravel::auth::Auth;
use laravel::prelude::*;
use route_macros::get;

use crate::http::handlers::public::landing_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::impersonation::{IMPERSONATOR_SESSION_KEY, RETURN_URL_SESSION_KEY, redeem_handoff};
use crate::models::{TenantUser, User};
use crate::tenancy::current_tenant_id;

/// Where a platform admin's impersonation link lands on a tenant's domain: signs them in here as
/// the user, remembering who they really are and where to send them back to.
#[get(
    path = "/impersonation/handoff/{token}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(auth: Auth<User>, session: Session, Params(token): Params<String>) -> laravel::Result<Redirect> {
    let Some(handoff) = redeem_handoff(&token).await? else {
        laravel::abort!(
            StatusCode::NOT_FOUND,
            "This impersonation link has expired or was already used."
        );
    };

    if current_tenant_id() != Some(handoff.tenant_id)
        || !TenantUser::is_member(handoff.tenant_id, handoff.user_id).await?
    {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    let impersonator = User::find_or_fail(handoff.impersonator_id).await?;
    if !impersonator.is_platform_admin() || impersonator.is_disabled() {
        laravel::abort!(StatusCode::FORBIDDEN);
    }

    let target = User::find_or_fail(handoff.user_id).await?;

    tracing::info!(
        impersonator_id = %impersonator.id,
        user_id = %target.id,
        tenant_id = %handoff.tenant_id,
        "Impersonation started from the platform"
    );

    session.put(IMPERSONATOR_SESSION_KEY, impersonator.id);
    session.put(RETURN_URL_SESSION_KEY, handoff.return_url);
    auth.login(&target).await?;

    Ok(Redirect::to(landing_page::path()))
}
