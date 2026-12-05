pub mod ensure_either_trusted_external_domain_or_platform_domain;
pub mod ensure_platform_admin;
pub mod ensure_tenant_membership;
pub mod ensure_trusted_external_domain;
mod handle_inertia_requests;
pub mod identify_tenant;
pub mod is_platform_domain;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use handle_inertia_requests::SharedPageProps;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
