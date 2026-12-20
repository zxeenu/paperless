use crate::models::tenant::Tenant;
use crate::tenancy::CurrentTenant;
use laravel::context;
use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn identify_tenant(mut request: Request, next: Next) -> Response {
    let domain = request.host().to_lowercase();

    tracing::info!(domain = %domain, "Resolving tenant");

    match Tenant::query().filter(Tenant::domain.eq(&domain)).first().await {
        Ok(Some(tenant)) => {
            tracing::info!(
                tenant_id = %tenant.id,
                tenant_name = %tenant.name,
                domain = %domain,
                "Tenant resolved"
            );

            context::add_hidden("tenant_id", tenant.id);

            tracing::debug!(
                tenant_id = %tenant.id,
                "Tenant context established"
            );
            request.extensions_mut().insert(CurrentTenant(tenant));
        }
        Ok(None) => {
            tracing::debug!(domain = %domain, "No tenant found; continuing without tenant context");
        }
        Err(error) => {
            tracing::error!(
                domain = %domain,
                error = %error,
                "Failed to resolve tenant"
            );
        }
    }

    next.run(request).await
}
