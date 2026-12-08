use laravel::auth::Auth;
use laravel::config::Section;
use laravel::prelude::*;
use route_macros::get;

use crate::config::registration::Registration;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{TenantUser, User};
use crate::registration::redeem_handoff;
use crate::tenancy::current_tenant_id;

/// Where a new organization's sign-up lands on its own domain: signs its first admin in here.
#[get(
    path = "/register/handoff/{token}",
    group = Web,
    responses(302, 404),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(
    registration: Section<Registration>,
    auth: Auth<User>,
    Params(token): Params<String>,
) -> laravel::Result<Redirect> {
    if !registration.enabled {
        laravel::abort!(404);
    }

    let Some(handoff) = redeem_handoff(&token).await? else {
        laravel::abort!(
            404,
            "This sign-in link has expired or was already used. Sign in with your email and password."
        );
    };

    if current_tenant_id() != Some(handoff.tenant_id)
        || !TenantUser::is_member(handoff.tenant_id, handoff.user_id).await?
    {
        laravel::abort!(404);
    }

    let user = User::find_or_fail(handoff.user_id).await?;
    auth.login(&user).await?;

    Ok(Redirect::to("/"))
}
