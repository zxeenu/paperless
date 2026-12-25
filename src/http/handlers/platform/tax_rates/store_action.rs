use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::time::{Timestamp, civil};
use laravel::validation::Valid;
use route_macros::post;

use crate::billing::TIMEZONE;
use crate::http::handlers::platform::plans::invalid;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::tax_rate::{format_rate, parse_rate};
use crate::models::{TaxCategory, TaxRate};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTaxRateRequest {
    /// An ISO 3166 country code, such as `MV`.
    #[transform(uppercase)]
    #[validate(required, alpha, min_length(2), max_length(2))]
    pub region: String,
    pub category: TaxCategory,
    /// Shown on charges, such as `GST`.
    #[validate(required, max_length(50))]
    pub name: String,
    /// A percentage from 0 to 100 with at most two decimals, such as `8` or `8.50`.
    #[validate(required, max_length(10))]
    pub rate: String,
    /// The day it takes effect, in Maldives time, such as `2027-01-01`.
    #[validate(required, max_length(10))]
    pub starts_on: String,
}

/// Adds a tax rate for a region and category from a day on. The rate in force until then ends
/// that day, so what was charged before keeps its rate. Refuses (`422`) a day no later than the
/// latest rate's start.
#[post(
    path = "/platform/tax-rates",
    group = Platform,
    body = StoreTaxRateRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, Valid(request): Valid<StoreTaxRateRequest>) -> laravel::Result<HttpResponse> {
    let Some(hundredths) = parse_rate(&request.rate) else {
        return Err(invalid(
            "rate",
            "Give a percentage from 0 to 100, with at most two decimals.",
        ));
    };
    let Ok(day) = request.starts_on.trim().parse::<civil::Date>() else {
        return Err(invalid("starts_on", "Give a day, such as 2027-01-01."));
    };
    let starts = day.at(0, 0, 0, 0).in_tz(TIMEZONE)?.timestamp();

    let latest = TaxRate::query()
        .filter(TaxRate::region.eq(&request.region) & TaxRate::category.eq(request.category))
        .order_by(TaxRate::valid_from.desc())
        .first()
        .await?;
    if let Some(latest) = &latest
        && latest.valid_from >= starts
    {
        return Err(invalid(
            "starts_on",
            "Must be after the day the latest rate took effect.",
        ));
    }

    let name = request.name.trim().to_string();
    db::transaction(async |_| {
        TaxRate::query()
            .filter(
                TaxRate::region.eq(&request.region)
                    & TaxRate::category.eq(request.category)
                    & TaxRate::valid_until.is_null(),
            )
            .update()
            .valid_until(Some(starts))
            .await?;
        create!(TaxRate {
            region: request.region.clone(),
            category: request.category,
            name: name.clone(),
            rate: format_rate(hundredths),
            valid_from: starts,
            valid_until: None::<Timestamp>,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{name} of {}% in {} from {} was added.",
                format_rate(hundredths),
                request.region,
                request.starts_on.trim()
            )),
        )
        .back())
}
