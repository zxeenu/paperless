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
    let user = match auth.user().await? {
        Some(user) => user,
        None => {
            tracing::warn!("Tenant membership check failed: unauthenticated user");
            laravel::abort!(StatusCode::UNAUTHORIZED);
        }
    };

    tracing::info!(
        tenant_id = %tenant.id,
        user_id = %user.id,
        "Checking tenant membership"
    );

    match TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(user.id))
        .first()
        .await?
    {
        Some(_) => {
            tracing::debug!(
                tenant_id = %tenant.id,
                user_id = %user.id,
                "Tenant membership verified"
            );
        }
        None => {
            tracing::warn!(
                tenant_id = %tenant.id,
                user_id = %user.id,
                "User is not a member of this tenant"
            );
            laravel::abort!(StatusCode::FORBIDDEN);
        }
    }

    Ok(next.run(request).await)
}
