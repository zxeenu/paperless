use laravel::auth::Authenticated;
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::invitations::{INVITATION_LINK, send_invitation};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User, UserCreationRequest};

/// Sends any organization's invitation again, with a new link that works for another week; the
/// old link stops working.
#[post(
    path = "/platform/invitations/{user_creation_request}/email",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut invitation): Bound<UserCreationRequest>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    invitation.ensure_open()?;

    let tenant = Tenant::find_or_fail(invitation.tenant_id).await?;
    let token = invitation.renew().await?;
    if let Some(link) = send_invitation(&invitation, &token, &tenant, &admin, &request.url()).await? {
        inertia.flash(INVITATION_LINK, link);
    }

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("The invitation to {} was sent again.", invitation.email)),
        )
        .back())
}
