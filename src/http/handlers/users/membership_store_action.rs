use laravel::auth::{Authenticated, Authorizable};
use laravel::http::{Request, StatusCode};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::billing::CurrentPlan;
use crate::http::invitations::{INVITATION_LINK, send_invitation};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{InvitedAccess, TenantUser, TenantUserRemoval, User, UserCreationRequest, UserPolicy};
use crate::tenancy::CurrentTenant;

/// Invites someone removed from the organization back in, with the role, role assignments and
/// direct grants they had when removed once they accept. Only for former members; others are
/// invited by email.
#[post(
    path = "/users/{user}/membership",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    plan: CurrentPlan,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    if TenantUser::is_member(tenant.id, user.id).await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            crate::tr!("users.alreadyBelongsToThe", name = user.name)
        );
    }
    if TenantUserRemoval::latest(tenant.id, user.id).await?.is_none() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    if UserCreationRequest::is_open_for(tenant.id, &user.email).await? {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("users.theyveAlreadyBeenInvited"));
    }
    if let Some(message) = plan.seats_full().await? {
        laravel::abort!(StatusCode::CONFLICT, message);
    }

    let (invitation, token) =
        UserCreationRequest::invite(tenant.id, &user.email, viewer.id, InvitedAccess::Former).await?;
    if let Some(link) = send_invitation(&invitation, &token, &tenant, &viewer, &request.url()).await? {
        inertia.flash(INVITATION_LINK, link);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.wasInvitedAndThe", email = user.email)),
        )
        .back())
}
