use laravel::mail::{self, Mailable};

use crate::http::cross_domain::url_on;
use crate::http::handlers::invitation_acceptances;
use crate::models::{Tenant, User, UserCreationRequest};

/// The flash key carrying an invitation link back to the page that made it.
pub const INVITATION_LINK: &str = "invitation_link";

#[derive(Mailable)]
#[mail(subject = "You're invited to {organization} on Paperless")]
pub struct InvitationEmail {
    pub organization: String,
    pub inviter: String,
    pub url: String,
}

/// Emails the invitation's link, which opens on the organization's domain, and returns it, so
/// whoever sent it can also hand it over directly.
pub async fn send_invitation(
    invitation: &UserCreationRequest,
    token: &str,
    tenant: &Tenant,
    inviter: &User,
    current_url: &str,
) -> laravel::Result<String> {
    let url = url_on(
        current_url,
        &tenant.domain,
        &invitation_acceptances::create_page::path(token),
    );

    mail::to(invitation.email.as_str())
        .queue(InvitationEmail {
            organization: tenant.name.clone(),
            inviter: inviter.name.clone(),
            url: url.clone(),
        })
        .await?;

    Ok(url)
}
