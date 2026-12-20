use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::validation::{ValidRequest, Validate};
use route_macros::post;
use serde::{Deserialize, Serialize};

use crate::models::{NotificationDelivery, User};
use crate::tenancy::CurrentTenant;

#[derive(Deserialize, Validate, schemars::JsonSchema)]
#[validate(authenticated)]
pub struct MarkReadRequest {
    /// The notification to mark read; every unread one when left out.
    pub id: Option<uuid::Uuid>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct MarkReadResponse {
    pub unread_count: u64,
}

/// Marks one of the person's inbox notifications read, or all of them.
#[post(path = "/notification-reads", group = Web, body = MarkReadRequest, responses(StatusCode::OK))]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    request: ValidRequest<MarkReadRequest>,
) -> laravel::Result<Json<MarkReadResponse>> {
    NotificationDelivery::mark_read(tenant.id, user.id, request.id).await?;

    Ok(Json(MarkReadResponse {
        unread_count: NotificationDelivery::unread_count(tenant.id, user.id).await?,
    }))
}
