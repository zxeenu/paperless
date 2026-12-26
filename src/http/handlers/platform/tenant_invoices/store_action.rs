use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::billing::invoices;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Tenant;

/// Bills the organization now for everything it was approved to be billed monthly and isn't on
/// an invoice yet, one invoice per currency. Nothing owed, no invoice. Refused while impersonating.
#[post(
    path = "/platform/tenants/{tenant}/invoices",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, Bound(tenant): Bound<Tenant>) -> laravel::Result<HttpResponse> {
    let now = laravel::now().timestamp();
    let issued = invoices::issue(&tenant, invoices::month_start(now)?, now).await?;

    let message = if issued.is_empty() {
        format!("{} owes nothing to invoice.", tenant.name)
    } else {
        let numbers: Vec<_> = issued.iter().map(|invoice| invoice.number.as_str()).collect();
        format!("{} was issued to {}.", numbers.join(", "), tenant.name)
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
