use laravel::auth::{Auth, Authenticated};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;
use route_macros::delete;

use crate::http::handlers::users::users_page;
use crate::impersonation::{IMPERSONATOR_SESSION_KEY, RETURN_URL_SESSION_KEY};
use crate::models::{TenantUser, User};
use crate::tenancy::CurrentTenant;

/// Switches back to the user who started impersonating. A platform admin who came from the
/// platform is sent back there, still signed in here only if they belong to this organization.
#[delete(path = "/impersonation", group = Web, responses(StatusCode::FOUND, StatusCode::CONFLICT))]
pub async fn handler(
    auth: Auth<User>,
    inertia: Inertia,
    impersonated: Authenticated<User>,
    tenant: Option<CurrentTenant>,
    session: Session,
) -> laravel::Result<HttpResponse> {
    let Some(impersonator_id) = session.pull::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY) else {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("users.youArentImpersonatingAnyone"));
    };

    tracing::info!(%impersonator_id, user_id = %impersonated.id, "Impersonation stopped");

    let impersonator = User::find_or_fail(impersonator_id).await?;
    let return_url = session.pull::<String>(RETURN_URL_SESSION_KEY);

    let belongs_here = match tenant {
        Some(CurrentTenant(tenant)) => TenantUser::is_member(tenant.id, impersonator.id).await?,
        None => false,
    };

    if return_url.is_none() || belongs_here {
        auth.login(&impersonator).await?;
    } else {
        auth.logout().await?;
    }

    Ok(inertia.location(return_url.unwrap_or_else(users_page::path)))
}
