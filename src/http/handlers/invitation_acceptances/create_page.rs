use std::collections::BTreeMap;

use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use route_macros::get;
use serde::Serialize;

use super::open_invitation;
use crate::http::handlers::legal_documents::LegalAgreement;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::legal::{LegalDocumentKind, LegalLibrary};
use crate::models::{AliasField, Language, User};
use crate::tenancy::CurrentTenant;

#[derive(Serialize, schemars::JsonSchema)]
pub struct AcceptInvitationPageProps {
    pub token: String,
    /// The invitation, or `null` when the link is unknown, used, revoked or expired, which the
    /// page doesn't tell apart.
    pub invitation: Option<InvitationDetails>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct InvitationDetails {
    pub email: String,
    pub organization: String,
    /// The email already has an account, so accepting only adds the membership, and asks for that
    /// account's password.
    pub has_account: bool,
    /// The terms and privacy policy in force they agree to by joining; empty before either is
    /// published.
    pub agreements: Vec<LegalAgreement>,
    /// The organization's languages besides English, a name in each needed for a new account;
    /// empty when it uses only English, or the email has an account.
    pub aliases: Vec<AliasField>,
}

/// Where an invitation's link leads: a form for the person's name and password, or for the password of
/// the account they already have.
#[get(
    path = "/invitations/{token}",
    group = Web,
    responses(StatusCode::OK, StatusCode::TOO_MANY_REQUESTS),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = AcceptInvitationPageProps
)]
pub async fn handler(
    tenant: Option<CurrentTenant>,
    library: Inject<LegalLibrary>,
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Page> {
    rate_limit::attempt(&format!("invitation-page:{}", request.ip()), Limit::per_minute(30)).await??;

    let invitation = match open_invitation(&token, tenant.as_ref()).await?.zip(tenant) {
        Some((invitation, CurrentTenant(tenant))) => {
            let has_account = User::query().filter(User::email.eq(&invitation.email)).exists().await?;
            let aliases = if has_account {
                Vec::new()
            } else {
                AliasField::list(
                    &Language::of_organization(invitation.tenant_id).await?,
                    &BTreeMap::new(),
                )
            };
            Some(InvitationDetails {
                organization: tenant.name,
                has_account,
                aliases,
                agreements: library
                    .in_force_among(&LegalDocumentKind::FOR_MEMBERS)
                    .iter()
                    .map(LegalAgreement::of)
                    .collect(),
                email: invitation.email,
            })
        }
        None => None,
    };

    Ok(inertia::render(
        "AcceptInvitation",
        AcceptInvitationPageProps { token, invitation },
    ))
}
