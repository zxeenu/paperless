use laravel::http::StatusCode;
use laravel::{
    config::Section,
    http::{Next, Request, Response, middleware},
};

use crate::config::{domains::Domains, trusted_external_domains::TrustedExternalDomains};

#[middleware]
pub async fn ensure_either_trusted_external_domain_or_platform_domain(
    platform_domains: Section<Domains>,
    trusted_domains: Section<TrustedExternalDomains>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let host = request.host();

    let is_platform_domain = host.eq_ignore_ascii_case(&platform_domains.platform);
    let is_trusted_external_domain = trusted_domains.contains(&host);

    if !is_platform_domain && !is_trusted_external_domain {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(next.run(request).await)
}
