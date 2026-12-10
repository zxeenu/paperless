use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::validation::{ValidRequest, Validate};
use route_macros::post;
use serde::{Deserialize, Serialize};

use crate::models::{NotificationDelivery, User};
use crate::tenancy::current_tenant_id;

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
    request: ValidRequest<MarkReadRequest>,
) -> laravel::Result<Json<MarkReadResponse>> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    NotificationDelivery::mark_read(tenant_id, user.id, request.id).await?;

    Ok(Json(MarkReadResponse {
        unread_count: NotificationDelivery::unread_count(tenant_id, user.id).await?,
    }))
}
