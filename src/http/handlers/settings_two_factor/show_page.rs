use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::models::User;
use crate::tenancy::CurrentTenant;
use crate::two_factor;

#[derive(Serialize, schemars::JsonSchema)]
pub struct TwoFactorPageProps {
    pub title: String,
    /// Whether signing in asks for a code.
    pub enabled: bool,
    /// Whether they must have it here, so it can't be turned off.
    pub required: bool,
    /// The app being set up, until a first code confirms it.
    pub setup: Option<TwoFactorSetup>,
    /// How many unused recovery codes they have.
    pub recovery_codes_left: u64,
    /// Why they should make new recovery codes, when they're running out.
    pub few_recovery_codes: Option<String>,
}

/// What an authenticator app needs to add the account.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(inline)]
pub struct TwoFactorSetup {
    /// The QR code to scan, as an SVG document.
    pub qr_svg: String,
    /// The secret, for typing in by hand.
    pub secret: String,
}

/// The person's two-factor sign-in: set it up, see their recovery codes, or turn it off.
#[get(
    path = "/settings/two-factor",
    group = Web,
    props = TwoFactorPageProps,
    without_middleware(ensure_tenant_membership, ensure_two_factor)
)]
pub async fn handler(user: Authenticated<User>, tenant: Option<CurrentTenant>) -> laravel::Result<Page> {
    let setup = match (user.has_two_factor(), user.two_factor_secret.as_deref()) {
        (false, Some(secret)) => {
            let (_, qr_svg) = two_factor::setup_link(secret, &user.email)?;
            Some(TwoFactorSetup {
                qr_svg,
                secret: secret.clone(),
            })
        }
        _ => None,
    };

    let enabled = user.has_two_factor();
    let required = two_factor::required(&user, tenant.map(|CurrentTenant(tenant)| tenant.id)).await?;
    // Until someone who must have it has set it up, nothing else opens, so the page stands alone
    // without the sidebar.
    let component = if required && !enabled {
        "TwoFactorRequired"
    } else {
        "Settings/TwoFactor"
    };

    Ok(inertia::render(
        component,
        TwoFactorPageProps {
            title: "Two-factor sign-in".to_string(),
            enabled,
            required,
            setup,
            recovery_codes_left: two_factor::recovery_codes_left(&user) as u64,
            few_recovery_codes: two_factor::few_recovery_codes_warning(&user),
        },
    ))
}
