use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};

use crate::impersonation;
use crate::models::User;
use crate::tenancy::CurrentTenant;

/// Ends an impersonated session used anywhere but in the organization it was allowed in: accounts
/// are shared between organizations, so it would otherwise open every one the person belongs to.
/// Browsers keep the cookie to its own domain, so only a copied one gets here.
#[middleware]
pub async fn confine_impersonation(
    auth: Auth<User>,
    tenant: Option<CurrentTenant>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Ok(session) = request.session()
        && !impersonation::reaches(session, tenant.map(|CurrentTenant(tenant)| tenant.id))
    {
        let impersonator_id = impersonation::end(session);
        tracing::warn!(?impersonator_id, host = %request.host(), "Impersonated session used outside its organization");
        auth.logout().await?;
        laravel::abort!(StatusCode::FORBIDDEN);
    }

    Ok(next.run(request).await)
}
