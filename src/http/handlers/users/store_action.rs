use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::post;

use crate::billing::CurrentPlan;
use crate::http::invitations::{INVITATION_LINK, ensure_can_be_invited, send_invitation};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{InvitedAccess, User, UserCreationRequest, UserPolicy};
use crate::tenancy::CurrentTenant;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreUserRequest {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

/// Invites someone to the organization by email: they belong to it only once they accept. Whether
/// they already have an account, from another organization, isn't said.
#[post(
    path = "/users",
    group = Web,
    body = StoreUserRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    plan: CurrentPlan,
    inertia: Inertia,
    request: ValidRequest<StoreUserRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let email = request.email.trim().to_string();

    ensure_can_be_invited(tenant.id, &email).await?;
    plan.ensure_seat_free("email").await?;

    let (invitation, token) = UserCreationRequest::invite(tenant.id, &email, viewer.id, InvitedAccess::Member).await?;
    crate::billing::warnings::check(tenant.id).await;
    if let Some(link) = send_invitation(&invitation, &token, &tenant, &viewer, &request.request().url()).await? {
        inertia.flash(INVITATION_LINK, link);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.wasInvitedAndThe", email = email)),
        )
        .back())
}
