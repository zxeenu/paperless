//! The plans organizations may subscribe to, with the workflow types and packs each offers.

pub mod plans_page;
pub mod store_action;
pub mod update_action;

use laravel::validation::InvalidInput;

use laravel::db::sqlx::types::uuid;
use laravel::model::create;

use crate::models::{Plan, PlanInterval, PlanTenant, Tenant};
use crate::money::{Currency, Money};

/// A plan's name, price, term and limits, as the plan form sends them.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct SavePlanRequest {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    /// As typed, such as `1250.50`.
    #[validate(required, max_length(30))]
    pub price: String,
    /// Can't change once the plan exists.
    #[validate(required)]
    pub currency: Currency,
    #[validate(required)]
    pub interval: PlanInterval,
    /// Empty for no limit.
    #[validate(min_value(1))]
    pub max_seats: Option<i64>,
    /// Empty for no limit.
    #[validate(min_value(1))]
    pub max_storage_bytes: Option<i64>,
    /// Offered only to `tenant_ids`, and not on the landing page.
    #[serde(default)]
    pub private: bool,
    /// The organizations a private plan is offered to.
    #[serde(default)]
    #[validate(distinct, each(exists(Tenant::id)))]
    pub tenant_ids: Vec<uuid::Uuid>,
}

/// Offers a private plan to exactly `tenant_ids`, or a public one to no one in particular.
pub async fn offer(plan: &Plan, tenant_ids: &[uuid::Uuid]) -> laravel::Result<()> {
    PlanTenant::query()
        .filter(PlanTenant::plan_id.eq(plan.id))
        .delete()
        .await?;
    if !plan.private {
        return Ok(());
    }
    for tenant_id in tenant_ids {
        create!(PlanTenant {
            plan_id: plan.id,
            tenant_id: *tenant_id,
        })
        .await?;
    }

    Ok(())
}

/// An amount typed in `currency`, or a `422` on `field`.
pub fn parse_price(field: &str, text: &str, currency: Currency) -> laravel::Result<Money> {
    Money::parse(text, currency).ok_or_else(|| {
        let mut errors = InvalidInput::new();
        errors.add(
            field,
            format!(
                "Enter an amount such as 1250.50, with at most {} decimals.",
                currency.digits()
            ),
        );
        errors.into()
    })
}

/// Refuses (`422` on `field`) with `message`.
pub fn invalid(field: &str, message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}
