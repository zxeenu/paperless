use laravel::auth::{Authenticated, Authorizable, Passwords};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::events::workflows::WorkflowChanged;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::{PASSWORD_RESET_LINK, send_reset_link};
use crate::messages::Message;
use crate::models::{Tenant, TenantUser, User, UserLog, UserPolicy, UserRole};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreUserRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

/// Adds someone to the organization. A new account gets an email to choose its password; someone
/// who already has an account, from another organization, just joins this one.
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
    passwords: Passwords<User>,
    request: ValidRequest<StoreUserRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let email = request.email.trim().to_string();

    let existing = User::query().filter(User::email.eq(&email)).first().await?;
    if let Some(user) = &existing
        && TenantUser::is_member(tenant_id, user.id).await?
    {
        let mut errors = InvalidInput::new();
        errors.add("email", "They already belong to this organization.");
        return Err(errors.into());
    }

    let mut reset_link = None;
    let (user, message) = match existing {
        Some(user) => {
            let message = format!(
                "{} already had an account, and now belongs to {}.",
                user.name, tenant.name
            );
            (user, message)
        }
        None => {
            let user = create!(User {
                name: request.name.trim().to_string(),
                email: email,
                role: UserRole::Customer,
                // Nobody knows it: they choose their own through the emailed link.
                password: laravel::str::random(64),
            })
            .await?;
            reset_link = send_reset_link(&passwords, &user, &request.request().url(), &tenant.domain).await?;

            let message = format!(
                "{} was added, and a link to choose a password is on its way.",
                user.name
            );
            (user, message)
        }
    };

    create!(TenantUser {
        tenant_id: tenant_id,
        user_id: user.id,
        role: "member",
    })
    .await?;
    UserLog::record(user.id, Some(tenant_id), Some(viewer.id), "membership.added", None).await?;
    WorkflowChanged::announce_for_signatory(tenant_id, user.id).await;

    // The modal shows the link too, for when the email is slow to arrive, or goes to a log locally.
    if let Some(link) = reset_link {
        inertia.flash(PASSWORD_RESET_LINK, link);
    }

    Ok(inertia.flash("message", Message::info(message)).back())
}
