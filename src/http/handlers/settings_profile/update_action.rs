use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::patch;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, User, UserLog};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateProfileRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    /// The timezone they read times in, by IANA name; `null` follows the organization's.
    #[validate(max_length(64))]
    pub timezone: Option<String>,
}

/// Changes the signed-in person's name and the timezone they read times in. Their email is who
/// they are, so it never changes.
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
    let timezone = request
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|timezone| !timezone.is_empty());
    if timezone.is_some_and(|timezone| !Tenant::is_timezone(timezone)) {
        let mut errors = InvalidInput::new();
        errors.add("timezone", crate::tr!("settings.chooseATimezoneFrom"));
        return Err(errors.into());
    }

    UserLog::record_details(&user, request.name.trim(), &user.email, None, user.id).await?;
    User::query()
        .filter(User::id.eq(user.id))
        .update()
        .name(request.name.trim().to_string())
        .timezone(timezone.map(str::to_string))
        .await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("settings.yourProfileIsSaved")))
        .back())
}
