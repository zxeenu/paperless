use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use super::organizations_of;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::i18n;
use crate::messages::Message;
use crate::models::{NotificationChannel, NotificationType, User};
use crate::notifications::{self, Test};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreNotificationTestRequest {
    /// The organization to send them in, one the admin belongs to.
    #[validate(required)]
    pub tenant_id: uuid::Uuid,
    /// A sample of this type in its own words; the general test notification without one.
    #[serde(default)]
    pub r#type: Option<NotificationType>,
    /// Language codes; every language Paperless writes in without them.
    #[serde(default)]
    pub languages: Option<Vec<String>>,
    /// Every channel without them.
    #[serde(default)]
    pub channels: Option<Vec<NotificationChannel>>,
}

/// Sends the platform admin a test notification, or a sample of one type, in the languages and on
/// the channels chosen (all of them unless chosen), through the outbox like any other
/// notification; the page's list shows each go out, or why it was skipped. Only to themself, so a
/// test never reaches anyone else.
#[post(
    path = "/platform/notification-tests",
    group = Platform,
    body = StoreNotificationTestRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<StoreNotificationTestRequest>,
) -> laravel::Result<HttpResponse> {
    let mut errors = InvalidInput::new();
    let organization = organizations_of(admin.id)
        .await?
        .into_iter()
        .find(|organization| organization.id == request.tenant_id);
    if organization.is_none() {
        errors.add("tenant_id", "Choose an organization you belong to.");
    }
    let every_language: Vec<&str> = i18n::LANGUAGES.iter().map(|(code, _)| *code).collect();
    let languages: Vec<&str> = match &request.languages {
        Some(chosen) => every_language
            .iter()
            .copied()
            .filter(|code| chosen.iter().any(|choice| choice == code))
            .collect(),
        None => every_language.clone(),
    };
    if languages.is_empty()
        || request
            .languages
            .as_ref()
            .is_some_and(|chosen| chosen.len() != languages.len())
    {
        errors.add(
            "languages",
            "Choose at least one of the languages notifications are written in.",
        );
    }
    let channels = request
        .channels
        .clone()
        .unwrap_or_else(|| NotificationChannel::ALL.to_vec());
    if channels.is_empty() {
        errors.add("channels", "Choose at least one channel.");
    }
    let Some(organization) = organization.filter(|_| errors.is_empty()) else {
        return Err(errors.into());
    };

    notifications::send_test(
        organization.id,
        &admin,
        Test {
            r#type: request.r#type.unwrap_or(NotificationType::Test),
            languages: &languages,
            channels: &channels,
        },
    )
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "Test notifications are on their way to you in {}. Each one is listed below as it's sent or skipped.",
                organization.name
            )),
        )
        .back())
}
