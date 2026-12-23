use crate::config::domains::Domains;
use crate::features;
use crate::http::cross_domain::url_on;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{ConfigKey, DynamicPlatformConfig, DynamicTenantConfig, PlatformConfigKey, Tenant};
use crate::registration::registration_open;
use crate::tenancy::CurrentTenant;
use laravel::config::Section;
use laravel::feature;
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
    /// Whether to offer "Find its sign-in page": on the platform domain, even where an
    /// organization shares it, since people from other organizations land there too.
    pub find_organization: bool,
    /// The platform's prefilled account, while the `sign_in_prefill` feature is on. Only on the
    /// platform domain: the account belongs to no organization, so it can't sign in on theirs.
    pub prefill_email: Option<String>,
    pub prefill_password: Option<String>,
}

/// The sign-in page, with the organization's name, logo and welcome message on its own domain.
#[get(
    path = "/login",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LoginPageProps
)]
#[laravel::auth::page(login)]
pub async fn handler(
    domains: Section<Domains>,
    tenant: Option<CurrentTenant>,
    request: Request,
) -> laravel::Result<Page> {
    let tenant = tenant.map(|CurrentTenant(tenant)| tenant);
    let welcome_message = match &tenant {
        Some(tenant) => Some(DynamicTenantConfig::text(tenant.id, ConfigKey::LoginWelcomeMessage).await?)
            .filter(|message| !message.trim().is_empty()),
        None => None,
    };

    let on_platform = domains.is_platform(&request.host());
    let (prefill_email, prefill_password) = if on_platform { prefill().await? } else { None }.unzip();

    Ok(inertia::render(
        "Login",
        LoginPageProps {
            organization_name: tenant.as_ref().map(|tenant| tenant.name.clone()),
            logo_url: tenant.as_ref().and_then(Tenant::logo_url),
            welcome_message,
            contact_email: DynamicPlatformConfig::contact_email().await?,
            registration_open: registration_open(&request.host()).await?,
            home_url: url_on(&request.url(), &domains.platform, &super::landing_page::path()),
            find_organization: on_platform,
            prefill_email,
            prefill_password,
        },
    ))
}

/// The email and password to fill in, if any. Both are needed: half an account helps nobody.
async fn prefill() -> laravel::Result<Option<(String, String)>> {
    if !feature::active(features::sign_in_prefill).await? {
        return Ok(None);
    }

    let email = DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillEmail).await?;
    let password = DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillPassword).await?;

    Ok(email.zip(password))
}
