use super::login_page;
use crate::config::domains::Domains;
use crate::http::handlers::registration::RegistrationStep;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::DynamicPlatformConfig;
use crate::registration::registration_open;
use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct LandingPageProps {
    /// Where to ask about an organisational setup: the platform's `contact_email_address`, if set.
    pub contact_email: Option<String>,
    /// Where "Try the demo" leads: the platform's `demo_url`, or this app's sign-in page.
    pub demo_url: String,
    /// Whether people can sign up and create their own organization here.
    pub registration_open: bool,
    /// Whether the PDF checker is open over the page, as it is at `/verify`.
    pub verifying: bool,
    /// The step of signing up open over the page, as it is at `/register` and the steps after it.
    pub registering: Option<RegistrationStep>,
}

/// The landing page's props, with nothing open over it.
pub async fn props(request: &Request) -> laravel::Result<LandingPageProps> {
    Ok(LandingPageProps {
        contact_email: DynamicPlatformConfig::contact_email().await?,
        demo_url: DynamicPlatformConfig::demo_url().await?,
        registration_open: registration_open(&request.host()).await?,
        verifying: false,
        registering: None,
    })
}

/// The public page guests see first on the platform domain; an organization's own domain sends
/// guests to its sign-in page instead. Signed-in people go on to their dashboard.
#[get(
    path = "/",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LandingPageProps
)]
pub async fn handler(domains: Section<Domains>, request: Request) -> laravel::Result<Response> {
    if !request.host().eq_ignore_ascii_case(&domains.platform) {
        return Ok(redirect!(login_page::handler).into_response());
    }

    Ok(inertia::render("Landing", props(&request).await?).into_response())
}
