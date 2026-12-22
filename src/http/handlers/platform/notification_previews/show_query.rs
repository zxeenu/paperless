use laravel::auth::Authenticated;
use laravel::http::Json;
use laravel::routing::Params;
use route_macros::get;

use crate::http::handlers::notifications::{NotificationPreviews, PreviewFor, language_options, previews};
use crate::models::{Language, NotificationChannel, NotificationType, User};

/// A sample of one notification type as the inbox, an email and Telegram show it, in every
/// language Paperless writes notifications in, as a made-up organization would send it.
#[get(
    path = "/platform/notification-previews/{type}",
    group = Platform,
    responses(StatusCode::OK, StatusCode::NOT_FOUND)
)]
pub async fn handler(
    admin: Authenticated<User>,
    Params(r#type): Params<NotificationType>,
) -> laravel::Result<Json<NotificationPreviews>> {
    let platform = laravel::config()
        .section::<crate::config::domains::Domains>()
        .platform
        .clone();

    Ok(Json(
        previews(
            r#type,
            PreviewFor {
                actor: &admin.name,
                organization: "Sample organization",
                domain: &platform,
                language: Language::ENGLISH.to_string(),
                languages: language_options().await?,
                channels: NotificationChannel::ALL.to_vec(),
            },
        )
        .await?,
    ))
}
