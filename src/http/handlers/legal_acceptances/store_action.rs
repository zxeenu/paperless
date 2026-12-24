use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use route_macros::post;

use crate::http::handlers::dashboard::dashboard_page;
use crate::http::middleware::ensure_legal_acceptance::ensure_legal_acceptance;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::legal::LegalLibrary;
use crate::models::{AcceptedFrom, LegalAcceptance, User};
use crate::tenancy::CurrentTenant;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct AcceptLegalDocuments {
    /// The `sha256` of each version the page showed, so nobody agrees to one that took effect
    /// since.
    #[validate(max_items(10))]
    pub documents: Vec<String>,
}

/// Records that someone agreed to the versions they were shown, with when and from where, then
/// lets them go on. A platform admin impersonating them can't agree for them.
#[post(
    path = "/legal/acceptances",
    group = Web,
    body = AcceptLegalDocuments,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation),
    // Agreeing comes before setting up two-factor, which would otherwise send them back here.
    without_middleware(ensure_two_factor, ensure_legal_acceptance)
)]
pub async fn handler(
    user: Authenticated<User>,
    library: Inject<LegalLibrary>,
    tenant: Option<CurrentTenant>,
    form: ValidRequest<AcceptLegalDocuments>,
) -> laravel::Result<Redirect> {
    let awaiting = library.awaiting(&user).await?;
    let mut shown = form.documents.clone();
    shown.sort();
    let mut expected: Vec<String> = awaiting.iter().map(|document| document.sha256.clone()).collect();
    expected.sort();
    if shown != expected {
        invalid!("documents" => crate::tr!("legal.theseChangedReload"));
    }

    let from = AcceptedFrom::request(form.request(), tenant.map(|CurrentTenant(tenant)| tenant.id));
    LegalAcceptance::record(&user, &awaiting, &from).await?;

    Ok(Redirect::to(dashboard_page::path()))
}
