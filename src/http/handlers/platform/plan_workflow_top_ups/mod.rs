//! Packs of extra workflows of one type that organizations on a plan may buy for their term.

pub mod destroy_action;
pub mod store_action;

/// A pack: how many workflows it adds and what it costs.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTopUpRequest {
    #[validate(required, min_value(1))]
    pub workflows: i64,
    /// As typed, in the plan's currency, such as `120.00`.
    #[validate(required, max_length(30))]
    pub price: String,
}
