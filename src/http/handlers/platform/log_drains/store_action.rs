use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use route_macros::post;

use crate::messages::Message;
use crate::models::User;

/// Copies the latest log files to storage now, rather than at the next quarter hour. In
/// production the app mounts every service's logs read-only, as the scheduler does.
#[post(path = "/platform/log-drains", group = Platform, responses(StatusCode::FOUND))]
pub async fn handler(_admin: Authenticated<User>, inertia: Inertia) -> laravel::Result<HttpResponse> {
    let drained = crate::log_drain::drain(laravel::now().date()).await?;

    let message = match drained.copied.len() {
        0 => "Nothing new to copy.".to_string(),
        1 => "Copied 1 log file.".to_string(),
        count => format!("Copied {count} log files."),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
