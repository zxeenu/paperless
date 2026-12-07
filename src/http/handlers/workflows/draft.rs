//! The levels and signatories of a draft workflow, as the builder sends them.

use std::collections::HashSet;

use laravel::db::sqlx::types::uuid;
use laravel::validation::{InvalidInput, Validate};
use serde::Deserialize;

use crate::models::TenantUser;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct SaveWorkflowRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_items(20))]
    pub levels: Vec<SaveWorkflowLevel>,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct SaveWorkflowLevel {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_items(50), distinct)]
    pub user_ids: Vec<uuid::Uuid>,
}

/// Signatories must belong to the tenant and appear only once in the workflow.
pub async fn ensure_signatories_are_members(
    tenant_id: uuid::Uuid,
    levels: &[SaveWorkflowLevel],
) -> laravel::Result<()> {
    let user_ids: Vec<uuid::Uuid> = levels.iter().flat_map(|level| level.user_ids.iter().copied()).collect();

    let members: HashSet<uuid::Uuid> = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.is_in(&user_ids))
        .pluck(TenantUser::user_id)
        .await?
        .into_iter()
        .collect();

    let mut errors = InvalidInput::new();
    let mut seen = HashSet::new();

    for (level_index, level) in levels.iter().enumerate() {
        for (user_index, user_id) in level.user_ids.iter().enumerate() {
            let field = format!("levels.{level_index}.user_ids.{user_index}");

            if !members.contains(user_id) {
                errors.add(field, "This signatory is not a member of the organization.");
            } else if !seen.insert(*user_id) {
                errors.add(field, "This signatory is already in another level.");
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}
