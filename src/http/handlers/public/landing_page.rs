use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::DynamicPlatformConfig;
use crate::registration::registration_open;
use laravel::http::Request;
use laravel::inertia::{self, Page};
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
}

/// The public page guests see first; signed-in people go on to their dashboard.
#[get(
    path = "/",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LandingPageProps
)]
pub async fn handler(request: Request) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Landing",
        LandingPageProps {
            contact_email: DynamicPlatformConfig::contact_email().await?,
            demo_url: DynamicPlatformConfig::demo_url().await?,
            registration_open: registration_open(&request.host()),
        },
    ))
}
