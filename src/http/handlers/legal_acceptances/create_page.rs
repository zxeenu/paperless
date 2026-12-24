use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::dashboard::dashboard_page;
use crate::http::handlers::legal_documents::LegalAgreement;
use crate::http::middleware::ensure_legal_acceptance::ensure_legal_acceptance;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::legal::LegalLibrary;
use crate::models::User;

#[derive(Serialize, schemars::JsonSchema)]
pub struct LegalAcceptancePageProps {
    /// What they're asked to agree to before going on.
    pub documents: Vec<LegalAgreement>,
}

/// Asks someone signed in to agree to the versions now in force they haven't agreed to yet, before
/// anything else; with nothing to agree to, it goes on to the dashboard.
#[get(
    path = "/legal/acceptance",
    group = Web,
    props = LegalAcceptancePageProps,
    responses(StatusCode::OK, StatusCode::FOUND),
    // Agreeing comes before setting up two-factor, which would otherwise send them back here.
    without_middleware(ensure_two_factor, ensure_legal_acceptance)
)]
pub async fn handler(user: Authenticated<User>, library: Inject<LegalLibrary>) -> laravel::Result<Response> {
    let awaiting = library.awaiting(&user).await?;
    if awaiting.is_empty() {
        return Ok(Redirect::to(dashboard_page::path()).into_response());
    }

    Ok(inertia::render(
        "Legal/Accept",
        LegalAcceptancePageProps {
            documents: awaiting.iter().map(LegalAgreement::of).collect(),
        },
    )
    .into_response())
}
