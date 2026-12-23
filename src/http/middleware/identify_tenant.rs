use crate::models::tenant::Tenant;
use crate::tenancy::CurrentTenant;
use laravel::context;
use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn identify_tenant(mut request: Request, next: Next) -> Response {
    let host = request.host();

    // A failed lookup carries on without a tenant, like an unknown domain.
    match Tenant::for_host(&host).await {
        Ok(Some(tenant)) => {
            context::add_hidden("tenant_id", tenant.id);
            request.extensions_mut().insert(CurrentTenant(tenant));
        }
        Ok(None) => {}
        Err(error) => {
            tracing::error!(domain = %host.to_lowercase(), error = %error, "Failed to resolve tenant");
        }
    }

    next.run(request).await
}
