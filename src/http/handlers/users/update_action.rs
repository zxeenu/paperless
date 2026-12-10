use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::managed_member;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{User, UserPolicy};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateUserRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    pub email: String,
}

/// Changes a member's name or email, when their account belongs to this organization alone.
#[patch(
    path = "/users/{user}",
    group = Web,
    body = UpdateUserRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(mut user): Bound<User>,
    request: ValidRequest<UpdateUserRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    managed_member(&viewer, tenant_id, &user).await?;

    user.update()
        .name(request.name.trim().to_string())
        .email(request.email.trim().to_string())
        .await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", user.name)))
        .back())
}
