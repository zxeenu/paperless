//! The workflow types a plan includes, each with how many may be started per term.

pub mod destroy_action;
pub mod store_action;
pub mod update_action;

use crate::models::WorkflowType;

/// A workflow type to add to a plan.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StorePlanWorkflowRequest {
    #[validate(required)]
    pub workflow_type: WorkflowType,
    /// Empty for no limit.
    #[validate(min_value(1))]
    pub max_per_term: Option<i64>,
}

/// How many workflows of the type may be started per term.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdatePlanWorkflowRequest {
    /// Empty for no limit.
    #[validate(min_value(1))]
    pub max_per_term: Option<i64>,
}
