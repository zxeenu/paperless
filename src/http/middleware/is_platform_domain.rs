use laravel::http::StatusCode;
use laravel::{
    config::Section,
    http::{Next, Request, Response, middleware},
};

use crate::config::domains::Domains;

#[middleware]
pub async fn is_platform_domain(domains: Section<Domains>, request: Request, next: Next) -> laravel::Result<Response> {
    let host = request.host();

    if !host.eq_ignore_ascii_case(&domains.platform) {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(next.run(request).await)
}
