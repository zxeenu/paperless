use super::login_page;
use crate::billing;
use crate::config::domains::Domains;
use crate::http::handlers::organization::plan_page::{TaxNote, WorkflowLimit};
use crate::http::handlers::registration::RegistrationStep;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{DynamicPlatformConfig, Plan, PlanInterval, TaxCategory, TaxRate};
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
    /// The plans on offer, cheapest first; empty while billing is off.
    pub plans: Vec<LandingPlan>,
    /// The tax added to prices in the Maldives, when the platform charges tax.
    pub tax: Option<TaxNote>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LandingPlan {
    pub name: String,
    pub description: Option<String>,
    /// Its price for a term before tax, such as `277.78 MVR`.
    pub price: String,
    /// What a term costs with the Maldives' tax added, such as `300.00 MVR`; the price itself
    /// while the platform charges no tax.
    pub total: String,
    pub free: bool,
    pub interval: Option<PlanInterval>,
    pub max_seats: Option<i64>,
    pub max_storage_bytes: Option<i64>,
    pub workflows: Vec<WorkflowLimit>,
}

/// The plans anyone may see on offer: not archived, not private, and not Unlimited, which is
/// only given. Totals carry `tax`, the Maldives' general rate.
async fn plans(tax: Option<&TaxRate>) -> laravel::Result<Vec<LandingPlan>> {
    if !billing::enabled().await? {
        return Ok(Vec::new());
    }

    let mut plans = Vec::new();
    for plan in Plan::query()
        .filter(Plan::archived_at.is_null() & Plan::unlimited.eq(false) & Plan::private.eq(false))
        .order_by(Plan::price_minor.asc())
        .get()
        .await?
    {
        let workflows = plan
            .workflows()
            .get()
            .await?
            .into_iter()
            .map(|row| WorkflowLimit {
                workflow_type: row.workflow_type,
                limit: row.max_per_term,
            })
            .collect();
        let price = plan.price();
        let total = tax.map_or(Some(price), |rate| price.checked_add(rate.on(price)));
        plans.push(LandingPlan {
            price: price.to_string(),
            total: total.unwrap_or(price).to_string(),
            free: plan.price_minor == 0,
            name: plan.name,
            description: plan.description,
            interval: plan.interval,
            max_seats: plan.max_seats,
            max_storage_bytes: plan.max_storage_bytes,
            workflows,
        });
    }

    Ok(plans)
}

/// The landing page's props, with nothing open over it.
pub async fn props(request: &Request) -> laravel::Result<LandingPageProps> {
    let tax = billing::tax::rate_in(
        billing::tax::DEFAULT_REGION,
        TaxCategory::General,
        laravel::now().timestamp(),
    )
    .await?;

    Ok(LandingPageProps {
        contact_email: DynamicPlatformConfig::contact_email().await?,
        demo_url: DynamicPlatformConfig::demo_url().await?,
        registration_open: registration_open(&request.host()).await?,
        verifying: false,
        registering: None,
        plans: plans(tax.as_ref()).await?,
        tax: tax.map(|rate| TaxNote {
            name: rate.name,
            rate: rate.rate,
        }),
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
    if !domains.is_platform(&request.host()) {
        return Ok(redirect!(login_page::handler).into_response());
    }

    Ok(inertia::render("Landing", props(&request).await?).into_response())
}
