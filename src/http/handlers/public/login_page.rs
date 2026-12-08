use crate::config::domains::Domains;
use crate::http::cross_domain::url_on;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{ConfigKey, DynamicPlatformConfig, DynamicTenantConfig, Tenant};
use crate::registration::registration_open;
use laravel::config::Section;
use laravel::http::Request;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct LoginPageProps {
    /// The organization served at this host, so people know whose sign-in page this is.
    /// `None` on the platform domain.
    pub organization_name: Option<String>,
    pub logo_url: Option<String>,
    /// The organization's own words under the title, if it chose any.
    pub welcome_message: Option<String>,
    /// Where to ask for help; the platform's `contact_email_address`.
    pub contact_email: Option<String>,
    /// Whether people can sign up here instead.
    pub registration_open: bool,
    /// The landing page on the platform domain, where "Home" leads from any domain.
    pub home_url: String,
}

#[get(
    path = "/login",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LoginPageProps
)]
#[laravel::auth::page(login)]
pub async fn handler(domains: Section<Domains>, request: Request) -> laravel::Result<Page> {
    let tenant = Tenant::for_host(&request.host()).await?;
    let welcome_message = match &tenant {
        Some(tenant) => Some(DynamicTenantConfig::text(tenant.id, ConfigKey::LoginWelcomeMessage).await?)
            .filter(|message| !message.trim().is_empty()),
        None => None,
    };

    Ok(inertia::render(
        "Login",
        LoginPageProps {
            organization_name: tenant.as_ref().map(|tenant| tenant.name.clone()),
            logo_url: tenant.as_ref().and_then(Tenant::logo_url),
            welcome_message,
            contact_email: DynamicPlatformConfig::contact_email().await?,
            registration_open: registration_open(&request.host()),
            home_url: url_on(&request.url(), &domains.platform, "/"),
        },
    ))
}
