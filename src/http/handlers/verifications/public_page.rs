use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use crate::config::domains::Domains;
use crate::http::handlers::public::landing_page::{self, LandingPageProps};
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

#[derive(Serialize, schemars::JsonSchema)]
pub struct VerifyPageProps {
    pub title: String,
}

/// The public page where anyone checks whether a PDF is a signed copy Paperless issued. On the
/// platform's domain it opens over the landing page, as a modal; on an organization's, which has
/// no landing page, it's a page of its own.
#[get(
    path = "/verify",
    group = Web,
    props = VerifyPageProps,
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(domains: Section<Domains>, request: Request) -> laravel::Result<Response> {
    if request.host().eq_ignore_ascii_case(&domains.platform) {
        return Ok(inertia::render(
            "Landing",
            LandingPageProps {
                verifying: true,
                ..landing_page::props(&request).await?
            },
        )
        .into_response());
    }

    Ok(inertia::render(
        "Verify",
        VerifyPageProps {
            title: "Check a signed PDF".to_string(),
        },
    )
    .into_response())
}
