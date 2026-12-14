use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use route_macros::get;
use serde::Serialize;

use super::open_invitation;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{Tenant, User};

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
    /// The email got an account since it was invited, so accepting only adds the membership and
    /// asks for no name or password.
    pub has_account: bool,
}

/// Where an invitation's link leads: a form for the person's name and password.
#[get(
    path = "/invitations/{token}",
    group = Web,
    responses(StatusCode::OK, StatusCode::TOO_MANY_REQUESTS),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = AcceptInvitationPageProps
)]
pub async fn handler(Params(token): Params<String>, request: Request) -> laravel::Result<Page> {
    rate_limit::attempt(&format!("invitation-page:{}", request.ip()), Limit::per_minute(30)).await??;

    let invitation = match open_invitation(&token).await? {
        Some(invitation) => Some(InvitationDetails {
            organization: Tenant::find_or_fail(invitation.tenant_id).await?.name,
            has_account: User::query().filter(User::email.eq(&invitation.email)).exists().await?,
            email: invitation.email,
        }),
        None => None,
    };

    Ok(inertia::render(
        "AcceptInvitation",
        AcceptInvitationPageProps { token, invitation },
    ))
}
