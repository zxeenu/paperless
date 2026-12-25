//! The tax on what organizations are charged: prices are before tax, which is added at the rate
//! for the organization's region and category in force that day. See `docs/billing-design.md` §9.

use laravel::model::create;
use laravel::time::{Timestamp, civil};

use super::TIMEZONE;
use crate::models::{DynamicPlatformConfig, TaxCategory, TaxRate, Tenant};
use crate::money::Money;

/// Where an organization is taxed unless set otherwise.
pub const DEFAULT_REGION: &str = "MV";

/// The tax on a charge, as charged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charged {
    pub name: String,
    /// As written, such as `8.00`.
    pub rate: String,
    pub tax: Money,
}

/// The rate in force at `at` for `region` and `category`, while the platform charges tax.
pub async fn rate_in(region: &str, category: TaxCategory, at: Timestamp) -> laravel::Result<Option<TaxRate>> {
    if !DynamicPlatformConfig::charges_tax().await? {
        return Ok(None);
    }

    let rates = TaxRate::query()
        .filter(TaxRate::region.eq(region) & TaxRate::category.eq(category) & TaxRate::valid_from.le(at))
        .order_by(TaxRate::valid_from.desc())
        .get()
        .await?;

    Ok(rates
        .into_iter()
        .find(|rate| rate.valid_until.is_none_or(|until| until > at)))
}

/// The rate the organization is charged at `at`.
pub async fn rate_for(tenant: &Tenant, at: Timestamp) -> laravel::Result<Option<TaxRate>> {
    rate_in(&tenant.region, tenant.tax_category, at).await
}

/// The tax on `amount` charged to `tenant_id` now, if any.
pub async fn charge(
    tenant_id: laravel::db::sqlx::types::uuid::Uuid,
    amount: Money,
) -> laravel::Result<Option<Charged>> {
    let tenant = Tenant::find_or_fail(tenant_id).await?;

    Ok(rate_for(&tenant, laravel::now().timestamp())
        .await?
        .map(|rate| Charged {
            tax: rate.on(amount),
            name: rate.name,
            rate: rate.rate,
        }))
}

/// Creates the rates every server starts with: the Maldives' GST, and the higher T-GST for
/// tourism businesses. Run once, by the migrations.
pub async fn seed_tax_rates() -> laravel::Result<()> {
    let since = civil::date(2023, 1, 1).at(0, 0, 0, 0).in_tz(TIMEZONE)?.timestamp();
    for (category, name, rate) in [
        (TaxCategory::General, "GST", "8.00"),
        (TaxCategory::Tourism, "T-GST", "17.00"),
    ] {
        create!(TaxRate {
            region: DEFAULT_REGION,
            category: category,
            name: name,
            rate: rate,
            valid_from: since,
            valid_until: None::<Timestamp>,
        })
        .await?;
    }

    Ok(())
}
