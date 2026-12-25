use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::{SavePlanRequest, invalid, parse_price};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Plan;
use crate::text;

/// Changes a plan. Raised limits apply to organizations on it at once; lowered limits and a new
/// price wait for each one's next term. An unlimited plan only takes a new name and description,
/// and the default plan stays free and public. A private plan is offered only to the
/// organizations chosen; organizations already on it keep it whoever it's offered to.
#[patch(
    path = "/platform/plans/{plan}",
    group = Platform,
    body = SavePlanRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(mut plan): Bound<Plan>,
    request: ValidRequest<SavePlanRequest>,
) -> laravel::Result<HttpResponse> {
    let name = text::clean_line(&request.name);
    let description = request.description.as_deref().map(str::trim).map(str::to_string);

    if plan.unlimited {
        plan.update().name(name).description(description).await?;
    } else {
        if request.currency != plan.currency {
            return Err(invalid("currency", "A plan's currency can't change once it's added."));
        }

        let price = parse_price("price", &request.price, plan.currency)?;

        if plan.is_default && price.minor != 0 {
            return Err(invalid(
                "price",
                "The default plan is the one organizations fall back to, so it stays free.",
            ));
        }

        if plan.is_default && request.private {
            return Err(invalid(
                "private",
                "The default plan is the one every organization starts on, so it can't be private.",
            ));
        }

        db::transaction(async |_| {
            plan.update()
                .name(name.clone())
                .description(description.clone())
                .price_minor(price.minor)
                .interval(Some(request.interval))
                .max_seats(request.max_seats)
                .max_storage_bytes(request.max_storage_bytes)
                .private(request.private)
                .await?;
            super::offer(&plan, &request.tenant_ids).await
        })
        .await?;
    }

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", plan.name)))
        .back())
}
