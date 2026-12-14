use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::events::workflows::WorkflowChanged;
use crate::http::invitations::{INVITATION_LINK, send_invitation};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, TenantUser, User, UserCreationRequest, UserLog, UserPolicy};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreUserRequest {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

/// Adds someone to the organization by email. Someone who already has an account, from another
/// organization, just joins this one; anyone else is invited, and their account is only made when
/// they accept and give their own name.
#[post(
    path = "/users",
    group = Web,
    body = StoreUserRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<StoreUserRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let email = request.email.trim().to_string();

    let Some(user) = User::query().filter(User::email.eq(&email)).first().await? else {
        if UserCreationRequest::is_open_for(tenant_id, &email).await? {
            let mut errors = InvalidInput::new();
            errors.add(
                "email",
                "They've already been invited. Resend the invitation from the list instead.",
            );
            return Err(errors.into());
        }

        let (invitation, token) = UserCreationRequest::invite(tenant_id, &email, viewer.id).await?;
        let link = send_invitation(&invitation, &token, &tenant, &viewer, &request.request().url()).await?;

        // The modal shows the link too, for when the email is slow to arrive, or goes to a log locally.
        inertia.flash(INVITATION_LINK, link);
        return Ok(inertia
            .flash(
                "message",
                Message::info(format!("{email} was invited, and the invitation is on its way.")),
            )
            .back());
    };

    if TenantUser::is_member(tenant_id, user.id).await? {
        let mut errors = InvalidInput::new();
        errors.add("email", "They already belong to this organization.");
        return Err(errors.into());
    }

    create!(TenantUser {
        tenant_id: tenant_id,
        user_id: user.id,
        role: "member",
    })
    .await?;
    UserLog::record(user.id, Some(tenant_id), Some(viewer.id), "membership.added", None).await?;
    WorkflowChanged::announce_for_signatory(tenant_id, user.id).await;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} already had an account, and now belongs to {}.",
                user.name, tenant.name
            )),
        )
        .back())
}
