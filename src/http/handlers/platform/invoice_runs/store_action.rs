use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::post;

use crate::billing::invoices;
use crate::http::handlers::platform::tenant_term_ends;
use crate::messages::Message;
use crate::models::Tenant;

/// Bills every organization for everything owed so far, as though the month had ended. Only
/// locally and in tests (`404` elsewhere), to try invoices without waiting for the 1st.
#[post(path = "/platform/invoice-runs", group = Platform, responses(StatusCode::FOUND, StatusCode::NOT_FOUND))]
pub async fn handler(inertia: Inertia) -> laravel::Result<HttpResponse> {
    if !tenant_term_ends::allowed() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    let now = laravel::now().timestamp();
    let from = invoices::month_start(now)?;
    let mut issued = 0;
    for tenant in Tenant::query().get().await? {
        issued += invoices::issue(&tenant, from, now).await?.len();
    }

    Ok(inertia
        .flash("message", Message::info(format!("{issued} invoices were issued.")))
        .back())
}
