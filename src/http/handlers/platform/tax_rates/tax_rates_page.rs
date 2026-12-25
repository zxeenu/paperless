use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{DynamicPlatformConfig, TaxCategory, TaxRate};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTaxRatesPageProps {
    pub title: String,
    /// Whether charges carry tax (the Charge tax setting).
    pub charges_tax: bool,
    /// By region and category, the latest first.
    pub rates: Vec<TaxRateItem>,
    pub categories: Vec<TaxCategoryOption>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TaxRateItem {
    pub id: uuid::Uuid,
    pub region: String,
    pub category: TaxCategory,
    pub name: String,
    /// A percentage, such as `8.00`.
    pub rate: String,
    pub valid_from: String,
    pub valid_until: Option<String>,
    /// In force today.
    pub current: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TaxCategoryOption {
    pub value: TaxCategory,
    pub label: String,
}

/// The tax rates by region and category, and whether the platform charges tax.
#[get(path = "/platform/tax-rates", group = Platform, props = PlatformTaxRatesPageProps)]
pub async fn handler() -> laravel::Result<Page> {
    let now = laravel::now().timestamp();
    let mut rates = TaxRate::query().order_by(TaxRate::valid_from.desc()).get().await?;
    rates.sort_by(|a, b| (&a.region, a.category.label()).cmp(&(&b.region, b.category.label())));

    Ok(inertia::render(
        "Platform/TaxRates/Index",
        PlatformTaxRatesPageProps {
            title: "Taxes".to_string(),
            charges_tax: DynamicPlatformConfig::charges_tax().await?,
            rates: rates
                .into_iter()
                .map(|rate| TaxRateItem {
                    current: rate.valid_from <= now && rate.valid_until.is_none_or(|until| until > now),
                    id: rate.id,
                    region: rate.region,
                    category: rate.category,
                    name: rate.name,
                    rate: rate.rate,
                    valid_from: rate.valid_from.to_string(),
                    valid_until: rate.valid_until.map(|until| until.to_string()),
                })
                .collect(),
            categories: TaxCategory::ALL
                .into_iter()
                .map(|category| TaxCategoryOption {
                    value: category,
                    label: category.label().to_string(),
                })
                .collect(),
        },
    ))
}
