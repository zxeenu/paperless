use laravel::config::Section;
use laravel::http::Request;
use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;

use crate::config::domains::Domains;
use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

/// Asks for an email address to send its organizations' sign-in pages to. Only on the platform
/// domain: an organization's own domain is already the page they're looking for.
#[get(
    path = "/find-organization",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(domains: Section<Domains>, request: Request) -> laravel::Result<Response> {
    if !request.host().eq_ignore_ascii_case(&domains.platform) {
        return Ok(Redirect::to(login_page::path()).into_response());
    }

    Ok(inertia::render("FindOrganization", serde_json::json!({})).into_response())
}
