//! The platform's feature flags: app-wide ones, and those switched per organization.

pub mod features_page;
pub mod update_action;

use laravel::http::StatusCode;
use std::collections::HashMap;

use laravel::db::sqlx::types::uuid;
use laravel::feature::{self, AnyFlag};

pub use features_page::LastChange;

use crate::models::FeatureChange;

/// Whether to turn a feature on or off.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateFeatureRequest {
    pub active: bool,
}

/// The on/off flag named in the path, if it's checked for the scope `S`; otherwise `404`.
pub(crate) fn switchable_flag<S: laravel::feature::HasFeatures>(name: &str) -> laravel::Result<AnyFlag> {
    feature::find(name)
        .filter(|flag| flag.is_for::<S>() && !flag.is_rich())
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
}

/// The latest change to each flag in each scope (`None` for app-wide), from changes loaded newest
/// first with their `changed_by`.
pub(crate) fn latest_changes(changes: &[FeatureChange]) -> HashMap<(String, Option<uuid::Uuid>), LastChange> {
    let mut latest = HashMap::new();
    for change in changes {
        latest
            .entry((change.feature.clone(), change.tenant_id))
            .or_insert_with(|| LastChange {
                by_name: change.changed_by.as_ref().map(|user| user.name.clone()),
                at: change.created_at.to_string(),
            });
    }

    latest
}
