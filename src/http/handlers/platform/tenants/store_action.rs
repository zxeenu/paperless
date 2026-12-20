use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::ensure_domain_is_a_host;
use crate::http::invitations::{INVITATION_LINK, send_invitation};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{InvitedAccess, PermissionName, Role, Tenant, TenantPermission, User, UserCreationRequest};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTenantRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, alpha_dash, max_length(100), unique(Tenant::slug))]
    pub slug: String,
    /// The host its members sign in on, such as `acme.example.com`.
    #[transform(lowercase)]
    #[validate(required, max_length(255), unique(Tenant::domain))]
    pub domain: String,
    /// The permissions it may use from the start.
    #[serde(default)]
    #[validate(distinct)]
    pub permissions: Vec<PermissionName>,
    /// Who to invite as the organization's first admin, if known yet.
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    pub admin_email: Option<String>,
}

/// Creates an organization with the permissions it may use, its protected Admin role, and, when
/// given, invites its first admin, who holds that role once they accept.
#[post(
    path = "/platform/tenants",
    group = Platform,
    body = StoreTenantRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<StoreTenantRequest>,
) -> laravel::Result<HttpResponse> {
    let domain = request.domain.trim().to_string();
    ensure_domain_is_a_host(&domain)?;
    let email = request
        .admin_email
        .as_deref()
        .map(str::trim)
        .filter(|email| !email.is_empty());

    let (tenant, invited) = db::transaction(async |_| {
        let tenant = create!(Tenant {
            name: request.name.trim().to_string(),
            slug: request.slug.trim().to_string(),
            domain: domain.clone(),
            timezone: "UTC",
        })
        .await?;

        TenantPermission::sync(tenant.id, &request.permissions, Some(admin.id)).await?;
        Role::ensure_admin(tenant.id).await?;

        let invited = match email {
            Some(email) => Some(UserCreationRequest::invite(tenant.id, email, admin.id, InvitedAccess::Admin).await?),
            None => None,
        };

        Ok((tenant, invited))
    })
    .await?;

    let message = match invited {
        Some((invitation, token)) => {
            let link = send_invitation(&invitation, &token, &tenant, &admin, &request.request().url()).await?;
            if let Some(link) = link {
                inertia.flash(INVITATION_LINK, link);
            }
            format!(
                "{} was created. {} was invited to be its admin.",
                tenant.name, invitation.email
            )
        }
        None => format!("{} was created. It has no admin yet.", tenant.name),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
