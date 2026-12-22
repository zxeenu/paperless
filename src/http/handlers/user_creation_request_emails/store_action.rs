use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::invitations::{INVITATION_LINK, send_invitation};
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{User, UserCreationRequest, UserPolicy};
use crate::tenancy::CurrentTenant;

/// Sends an invitation again, with a new link that works for another week; the old link stops
/// working. For those who may add people.
#[post(
    path = "/user-creation-requests/{user_creation_request}/email",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<UserCreationRequest>::new())
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    CurrentTenant(tenant): CurrentTenant,
    Bound(mut invitation): Bound<UserCreationRequest>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    invitation.ensure_open()?;

    let token = invitation.renew().await?;
    let link = send_invitation(&invitation, &token, &tenant, &viewer, &request.url()).await?;

    if let Some(link) = link {
        inertia.flash(INVITATION_LINK, link);
    }
    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theInvitationToWasSent", email = invitation.email)),
        )
        .back())
}
