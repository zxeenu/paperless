//! Platform admin screens, on the platform domain, across every tenant.

pub mod billing;
pub mod config_rules;
pub mod configs;
pub mod features;
pub mod impersonation_logs;
pub mod invitation_emails;
pub mod invoice_runs;
pub mod invoice_settlements;
pub mod languages;
pub mod legal_documents;
pub mod log_drains;
pub mod logs;
pub mod memberships;
pub mod navigation;
pub mod notification_previews;
pub mod notification_retries;
pub mod notification_settings;
pub mod notification_tests;
pub mod notifications;
pub mod order_decisions;
pub mod payment_reviews;
pub mod payment_slips;
pub mod permission_assignments;
pub mod plan_archives;
pub mod plan_workflow_top_ups;
pub mod plan_workflows;
pub mod plans;
pub mod role_assignments;
pub mod role_protections;
pub mod settings;
pub mod tax_rates;
pub mod tenant_config_rules;
pub mod tenant_features;
pub mod tenant_invitations;
pub mod tenant_invoices;
pub mod tenant_logos;
pub mod tenant_permission_copies;
pub mod tenant_permissions;
pub mod tenant_plans;
pub mod tenant_renewals;
pub mod tenant_term_ends;
pub mod tenants;
pub mod test_errors;
pub mod users;

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use serde::Serialize;

use crate::models::{Tenant, TenantUser};

/// An organization, as lists and pickers show it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TenantOption {
    pub id: uuid::Uuid,
    pub name: String,
    pub domain: String,
}

impl From<&Tenant> for TenantOption {
    fn from(tenant: &Tenant) -> Self {
        TenantOption {
            id: tenant.id,
            name: tenant.name.clone(),
            domain: tenant.domain.clone(),
        }
    }
}

/// The tenant, which the user must belong to.
async fn membership_tenant(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<Tenant> {
    let tenant = Tenant::find(tenant_id)
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    if !TenantUser::is_member(tenant.id, user_id).await? {
        laravel::abort!(StatusCode::NOT_FOUND, "They aren't a member of that organization.");
    }

    Ok(tenant)
}
