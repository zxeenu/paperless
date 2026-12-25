use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::put;

use crate::billing;
use crate::http::handlers::platform::plans::{invalid, parse_price};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Plan, RenewalPayment, Tenant};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateTenantRenewalRequest {
    pub automatic: bool,
    #[validate(required)]
    pub payment: RenewalPayment,
    /// A price agreed for renewing, as typed, such as `450.00`; empty for the plan's price.
    #[validate(max_length(30))]
    pub price: Option<String>,
}

/// Sets whether the organization's term renews by itself when it ends, how that's paid (billed
/// monthly, paid ahead or waived) and at what price. Each term passes it on to the next. Turned on
/// to pay ahead within 7 days of the end, the renewal is asked for at once. Free and Unlimited
/// terms don't renew (`422`).
#[put(
    path = "/platform/tenants/{tenant}/renewal",
    group = Platform,
    body = UpdateTenantRenewalRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    Valid(request): Valid<UpdateTenantRenewalRequest>,
) -> laravel::Result<HttpResponse> {
    let mut term = billing::current_term(tenant.id).await?;
    let plan = Plan::find_or_fail(term.plan_id).await?;
    if request.automatic && (plan.is_default || plan.unlimited || term.ends_at.is_none()) {
        return Err(invalid(
            "automatic",
            &format!(
                "{} renews by itself, or never ends: there's nothing to renew.",
                plan.name
            ),
        ));
    }
    let price = match request
        .price
        .as_deref()
        .map(str::trim)
        .filter(|price| !price.is_empty())
    {
        Some(price) => Some(parse_price("price", price, term.currency)?.minor),
        None => None,
    };

    term.update()
        .renews_automatically(request.automatic)
        .renewal_payment(request.payment)
        .renewal_price_minor(price)
        .await?;
    if !request.automatic || request.payment != RenewalPayment::PayAhead {
        billing::renewals::cancel_unpaid_renewals(&term, "Automatic renewal was changed.").await?;
    }
    billing::renewals::prepare_renewal(tenant.id).await?;

    let message = if request.automatic {
        format!("{} renews {} automatically.", tenant.name, plan.name)
    } else {
        format!("{} won't renew {} automatically.", tenant.name, plan.name)
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
