use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::{SavePlanRequest, parse_price};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Plan;
use crate::text;

/// Adds a plan organizations may subscribe to, or only the organizations chosen when it's
/// private. It includes no workflow types until some are added.
#[post(
    path = "/platform/plans",
    group = Platform,
    body = SavePlanRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, request: ValidRequest<SavePlanRequest>) -> laravel::Result<HttpResponse> {
    let price = parse_price("price", &request.price, request.currency)?;

    let plan = db::transaction(async |_| {
        let plan = create!(Plan {
            name: text::clean_line(&request.name),
            description: request.description.as_deref().map(str::trim).map(str::to_string),
            price_minor: price.minor,
            currency: request.currency,
            interval: Some(request.interval),
            max_seats: request.max_seats,
            max_storage_bytes: request.max_storage_bytes,
            private: request.private,
            archived_at: None,
        })
        .await?;
        super::offer(&plan, &request.tenant_ids).await?;

        Ok(plan)
    })
    .await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was added.", plan.name)))
        .back())
}
