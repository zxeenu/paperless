use laravel::{
    config::Section,
    http::{Next, Request, Response, middleware},
};

use crate::config::trusted_external_domains::TrustedExternalDomains;

#[middleware]
pub async fn ensure_trusted_external_domain(
    domains: Section<TrustedExternalDomains>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !domains.contains(&request.host()) {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}
