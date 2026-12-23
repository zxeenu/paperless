use crate::models::{tenant_user::TenantUser, user::User};
use crate::tenancy::CurrentTenant;
use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn ensure_tenant_membership(
    auth: Auth<User>,
    CurrentTenant(tenant): CurrentTenant,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        tracing::warn!("Tenant membership check failed: unauthenticated user");
        laravel::abort!(StatusCode::UNAUTHORIZED);
    };

    if !TenantUser::is_member(tenant.id, user.id).await? {
        tracing::warn!(
            tenant_id = %tenant.id,
            user_id = %user.id,
            "User is not a member of this tenant"
        );
        laravel::abort!(StatusCode::FORBIDDEN);
    }

    Ok(next.run(request).await)
}
