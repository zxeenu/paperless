pub mod alert_server_errors;
pub mod clean_text_input;
pub mod confine_impersonation;
pub mod ensure_either_trusted_external_domain_or_platform_domain;
pub mod ensure_not_production;
pub mod ensure_platform_admin;
pub mod ensure_registration_open;
pub mod ensure_rs_webhook_api_key;
pub mod ensure_tenant_membership;
pub mod ensure_tenant_ownership;
pub mod ensure_trusted_external_domain;
pub mod ensure_two_factor;
pub mod ensure_user_enabled;
pub mod ensure_version;
pub mod forbid_impersonation;
mod handle_inertia_requests;
pub mod identify_tenant;
pub mod is_platform_domain;
pub mod localize;
pub mod lock_model;
pub mod log_impersonation;
pub mod remember_origin;
pub mod security_headers;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use ensure_tenant_ownership::EnsureTenantOwnership;
pub use ensure_version::EnsureVersion;
pub use handle_inertia_requests::HandleInertiaRequests;
pub use handle_inertia_requests::SharedPageProps;
pub use lock_model::LockModel;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
