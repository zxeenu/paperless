use crate::models::tenant::Tenant;
use laravel::context;
use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn identify_tenant(request: Request, next: Next) -> Response {
    let domain = request.host().to_lowercase();

    let tenant = Tenant::query()
        .filter(Tenant::domain.eq(&domain))
        .first()
        .await
        .expect("Failed to resolve tenant from request domain")
        .expect("No tenant found for request domain");

    context::add_hidden("tenant_id", tenant.id);

    next.run(request).await
}
