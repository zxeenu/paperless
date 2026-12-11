use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::patch;

use crate::events::workflows::WorkflowChanged;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TenantUser, User, UserRole};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdatePlatformUserRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    pub platform_admin: bool,
    /// Blocks the user from signing in, and ends their sessions.
    pub disabled: bool,
}

/// Changes a user's details, makes them a platform admin or not, or disables their sign-in.
#[patch(
    path = "/platform/users/{user}",
    group = Platform,
    body = UpdatePlatformUserRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(mut user): Bound<User>,
    request: ValidRequest<UpdatePlatformUserRequest>,
) -> laravel::Result<HttpResponse> {
    let mut errors = InvalidInput::new();

    let email_taken = User::query()
        .filter(User::email.eq(&request.email) & User::id.ne(user.id))
        .exists()
        .await?;
    if email_taken {
        errors.add("email", "Another user already has this email address.");
    }
    if user.id == admin.id && !request.platform_admin {
        errors.add("platform_admin", "You can't remove your own platform admin access.");
    }
    if user.id == admin.id && request.disabled {
        errors.add("disabled", "You can't disable your own account.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let (disabled_at, disabled_by_user_id) = match (request.disabled, user.disabled_at) {
        (false, _) => (None::<Timestamp>, None),
        (true, None) => (Some(laravel::now().timestamp()), Some(admin.id)),
        (true, Some(disabled_at)) => (Some(disabled_at), user.disabled_by_user_id),
    };

    let disabling_changed = user.disabled_at.is_some() != request.disabled;
    user.update()
        .name(request.name.trim().to_string())
        .email(request.email.clone())
        .role(if request.platform_admin {
            UserRole::PlatformAdmin
        } else {
            UserRole::Customer
        })
        .disabled_at(disabled_at)
        .disabled_by_user_id(disabled_by_user_id)
        .await?;

    if disabling_changed {
        let tenant_ids = TenantUser::query()
            .filter(TenantUser::user_id.eq(user.id))
            .pluck(TenantUser::tenant_id)
            .await?;
        for tenant_id in tenant_ids {
            WorkflowChanged::announce_for_signatory(tenant_id, user.id).await;
        }
    }

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", user.name)))
        .back())
}
