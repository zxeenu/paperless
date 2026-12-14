use laravel::auth::{Authenticated, Authorizable};
use laravel::http::{Request, StatusCode};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::invitations::{INVITATION_LINK, send_invitation};
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User, UserCreationRequest, UserPolicy};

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
    Bound(mut invitation): Bound<UserCreationRequest>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    if !invitation.is_open() {
        laravel::abort!(
            StatusCode::CONFLICT,
            "This invitation was already used, revoked or has expired."
        );
    }

    let tenant = Tenant::find_or_fail(invitation.tenant_id).await?;
    let token = invitation.renew().await?;
    let link = send_invitation(&invitation, &token, &tenant, &viewer, &request.url()).await?;

    inertia.flash(INVITATION_LINK, link);
    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The invitation to {} was sent again.", invitation.email)),
        )
        .back())
}
