use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Tenant, User};

/// A feature flag switched on or off, app-wide or for one organization.
#[model]
pub struct FeatureChange {
    pub id: uuid::Uuid,
    /// The flag's name, such as `ops_telegram`.
    pub feature: String,
    /// The organization, for a flag switched per organization.
    pub tenant_id: Option<uuid::Uuid>,
    pub active: bool,
    /// Who switched it; empty when it was switched from the console.
    pub changed_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Option<Tenant>>,
    #[belongs_to(foreign_key = "changed_by_user_id")]
    pub changed_by: BelongsTo<Option<User>>,
}
