use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::Valid;
use route_macros::post;

use crate::billing;
use crate::http::handlers::platform::plans::invalid;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Invoice, InvoiceStatus, User};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct SettleInvoiceRequest {
    /// `paid` or `void`.
    pub status: InvoiceStatus,
    /// Required to void; the organization sees it.
    #[validate(max_length(1000))]
    pub reason: Option<String>,
}

/// Marks an open invoice paid (a payment made off the platform), which marks what it billed
/// paid, or voids it with a reason, which waives them. Refuses (`409`) an invoice already settled.
#[post(
    path = "/platform/invoices/{invoice}/settlement",
    group = Platform,
    body = SettleInvoiceRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(invoice): Bound<Invoice>,
    Valid(request): Valid<SettleInvoiceRequest>,
) -> laravel::Result<HttpResponse> {
    let reason = request
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
        .map(str::to_string);
    match request.status {
        InvoiceStatus::Open => return Err(invalid("status", "Choose paid or void.")),
        InvoiceStatus::Void if reason.is_none() => {
            return Err(invalid("reason", "Say why it's voided; the organization sees it."));
        }
        _ => {}
    }

    billing::invoices::settle(&invoice, request.status, &admin, reason.clone()).await?;
    billing::notices::invoice_changed(&invoice, request.status, reason.as_deref()).await;

    let message = match request.status {
        InvoiceStatus::Void => format!("{} was voided. What it billed is waived.", invoice.number),
        _ => format!("{} was marked paid.", invoice.number),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
