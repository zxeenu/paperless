use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::billing::CurrentPlan;
use crate::http::invitations::{INVITATION_LINK, ensure_can_be_invited, send_invitation};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{InvitedAccess, Tenant, User, UserCreationRequest};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTenantInvitationRequest {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    /// Whether they hold the organization's protected Admin role once they accept.
    #[serde(default)]
    pub as_admin: bool,
}

/// Invites someone to an organization by email, as its own Users page does, optionally as an
/// admin: they belong to it only once they accept.
#[post(
    path = "/platform/tenants/{tenant}/invitations",
    group = Platform,
    body = StoreTenantInvitationRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
    request: ValidRequest<StoreTenantInvitationRequest>,
) -> laravel::Result<HttpResponse> {
    let email = request.email.trim();
    ensure_can_be_invited(tenant.id, email).await?;
    CurrentPlan::load(tenant.id).await?.ensure_seat_free("email").await?;

    let access = if request.as_admin {
        InvitedAccess::Admin
    } else {
        InvitedAccess::Member
    };
    let (invitation, token) = UserCreationRequest::invite(tenant.id, email, admin.id, access).await?;
    crate::billing::warnings::check(tenant.id).await;
    if let Some(link) = send_invitation(&invitation, &token, &tenant, &admin, &request.request().url()).await? {
        inertia.flash(INVITATION_LINK, link);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{email} was invited to {}.", tenant.name)),
        )
        .back())
}
