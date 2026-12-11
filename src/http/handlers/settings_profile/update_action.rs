use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::patch;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{User, UserLog};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateProfileRequest {
    #[validate(required, max_length(255))]
    pub name: String,
}

/// Changes the signed-in person's name. Their email is who they are, so it never changes.
#[patch(
    path = "/settings/profile",
    group = Web,
    body = UpdateProfileRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<UpdateProfileRequest>,
) -> laravel::Result<HttpResponse> {
    UserLog::record_details(&user, request.name.trim(), &user.email, None, user.id).await?;
    User::query()
        .filter(User::id.eq(user.id))
        .update()
        .name(request.name.trim().to_string())
        .await?;

    Ok(inertia.flash("message", Message::info("Your profile is saved.")).back())
}
