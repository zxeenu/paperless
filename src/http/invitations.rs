use laravel::db::sqlx::types::uuid;
use laravel::mail::{self, Mailable};
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::http::cross_domain::url_on;
use crate::http::handlers::invitation_acceptances;
use crate::models::{DynamicTenantConfig, InvitedAccess, Tenant, TenantUser, User, UserCreationRequest};

/// The flash key carrying an invitation link back to the page that made it, in local development.
pub const INVITATION_LINK: &str = "invitation_link";

#[derive(Mailable)]
#[mail(subject = "{subject}")]
pub struct InvitationEmail {
    /// The organization's notification language: the person has no language of their own yet.
    pub language: String,
    pub subject: String,
    pub organization: String,
    pub inviter: String,
    pub url: String,
}

/// An invitation waiting to be accepted, as the organization's and the platform's pages list it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct InvitationListItem {
    pub id: uuid::Uuid,
    pub email: String,
    pub access: InvitedAccess,
    pub invited_at: String,
    pub expires_at: String,
}

impl From<UserCreationRequest> for InvitationListItem {
    fn from(invitation: UserCreationRequest) -> Self {
        InvitationListItem {
            id: invitation.id,
            access: invitation.access,
            invited_at: invitation.created_at.to_string(),
            expires_at: invitation.expires_at.to_string(),
            email: invitation.email,
        }
    }
}

/// Refuses (`422` on `email`) someone who already belongs to the organization or has an open
/// invitation to it.
pub async fn ensure_can_be_invited(tenant_id: uuid::Uuid, email: &str) -> laravel::Result<()> {
    let user = User::query().filter(User::email.eq(email)).first().await?;
    let problem = match user {
        Some(user) if TenantUser::is_member(tenant_id, user.id).await? => crate::tr!("users.theyAlreadyBelongTo"),
        _ if UserCreationRequest::is_open_for(tenant_id, email).await? => crate::tr!("users.theyveAlreadyBeenInvited"),
        _ => return Ok(()),
    };

    let mut errors = InvalidInput::new();
    errors.add("email", problem);
    Err(errors.into())
}

/// Emails the invitation's link, which opens on the organization's domain. Opening it proves the
/// address is theirs, so nobody else may see it, the inviter included: they could make the account
/// themselves. Returned only in local development, where email goes to a log.
pub async fn send_invitation(
    invitation: &UserCreationRequest,
    token: &str,
    tenant: &Tenant,
    inviter: &User,
    current_url: &str,
) -> laravel::Result<Option<String>> {
    let url = url_on(
        current_url,
        &tenant.domain,
        &invitation_acceptances::create_page::path(token),
    );

    let language = DynamicTenantConfig::notification_language(tenant.id).await?;
    mail::to(invitation.email.as_str())
        .queue(InvitationEmail {
            subject: crate::i18n::translate(
                &language,
                "mail.invitationSubject",
                &[("organization", tenant.name.clone())],
            ),
            language,
            organization: tenant.name.clone(),
            inviter: inviter.name.clone(),
            url: url.clone(),
        })
        .await?;

    Ok(laravel::config().app.env.is_local().then_some(url))
}
