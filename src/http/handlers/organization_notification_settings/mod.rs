//! The organization's choices of which notifications its members get, and whether they can
//! change them, where the platform allows it.

pub mod destroy_action;
pub mod update_action;

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;

use crate::models::{NotificationChannel, NotificationSettings, NotificationType};

/// Refuses with `409` when the platform decides this one for every organization.
async fn ensure_organization_may_change(
    tenant_id: uuid::Uuid,
    r#type: NotificationType,
    channel: NotificationChannel,
) -> laravel::Result<()> {
    let settings = NotificationSettings::load(Some(tenant_id), &[]).await?;
    if !settings.organization_may_change(r#type, channel) {
        laravel::abort!(
            StatusCode::CONFLICT,
            "Platform admins decide this one for every organization."
        );
    }

    Ok(())
}
