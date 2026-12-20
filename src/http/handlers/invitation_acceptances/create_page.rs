use std::collections::BTreeMap;

use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use route_macros::get;
use serde::Serialize;

use super::open_invitation;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{AliasField, Language, Tenant, User};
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
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Page> {
    rate_limit::attempt(&format!("invitation-page:{}", request.ip()), Limit::per_minute(30)).await??;

    let invitation = match open_invitation(&token, tenant).await? {
        Some(invitation) => {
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
                organization: Tenant::find_or_fail(invitation.tenant_id).await?.name,
                has_account,
                aliases,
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
