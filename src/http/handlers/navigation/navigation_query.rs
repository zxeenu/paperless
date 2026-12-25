use laravel::auth::Authenticated;
use laravel::http::Json;
use route_macros::get;
use serde::Serialize;

use crate::billing;
use crate::models::{ConfigKey, DynamicTenantConfig, NotificationDelivery, PermissionName, User};
use crate::tenancy::CurrentTenant;

/// What the sidebar and header offer the member, which pages leave out of their props so a
/// page load doesn't work it out each time; the frontend keeps it for a short while.
#[derive(Serialize, schemars::JsonSchema)]
pub struct Navigation {
    /// Whether to offer the Users page; mirrors `UserPolicy::view_any`.
    pub can_view_users: bool,
    /// Whether to offer the Roles page; mirrors `RolePolicy::manage`.
    pub can_manage_roles: bool,
    /// Whether to offer the Groups page; mirrors `GroupPolicy::manage`.
    pub can_manage_groups: bool,
    /// Whether to offer the Organization page; mirrors `TenantPolicy::manage`.
    pub can_manage_organization: bool,
    /// Whether to offer the organization's Plan page: `organization.manage`, with billing on.
    pub can_manage_plan: bool,
    /// Whether to offer the organization's Documents page; mirrors `DocumentPolicy::view_any`.
    pub can_view_all_documents: bool,
    /// Whether to offer the organization's Workflows page; mirrors `DocumentWorkflowPolicy::view_any`.
    pub can_view_all_workflows: bool,
    /// Whether to offer the organization's Folders page; mirrors `FolderPolicy::reassign`.
    pub can_reassign_folders: bool,
    /// Whether to offer the organization's impersonation logs; mirrors `ImpersonationLogPolicy::view_any`.
    pub can_view_impersonation_logs: bool,
    /// Whether to offer the organization's Notifications page; mirrors `NotificationSettingPolicy::manage`.
    pub can_manage_notifications: bool,
    /// Whether the sidebar offers the Folders page; the organization's `navigation.show_folders`.
    pub show_folders: bool,
    /// How many inbox notifications in this organization the member hasn't read, for the bell.
    pub unread_notifications: u64,
}

/// The member's navigation in this organization.
#[get(path = "/navigation", group = Web, responses(StatusCode::OK))]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
) -> laravel::Result<Json<Navigation>> {
    let held = user.held_permissions(tenant.id).await?;
    let can = |permission| held.contains(&permission);

    Ok(Json(Navigation {
        can_view_users: can(PermissionName::ViewUsers),
        can_manage_roles: can(PermissionName::ManageRoles),
        can_manage_groups: can(PermissionName::ManageGroups),
        can_manage_organization: can(PermissionName::ManageOrganization),
        can_manage_plan: can(PermissionName::ManageOrganization) && billing::enabled().await?,
        can_view_all_documents: can(PermissionName::ViewAnyDocument),
        can_view_all_workflows: can(PermissionName::ViewAnyWorkflow),
        can_reassign_folders: can(PermissionName::ReassignFolders),
        can_view_impersonation_logs: can(PermissionName::ViewImpersonationLogs),
        can_manage_notifications: can(PermissionName::ManageNotifications),
        show_folders: DynamicTenantConfig::flag(tenant.id, ConfigKey::ShowFolders).await?,
        unread_notifications: NotificationDelivery::unread_count(tenant.id, user.id).await?,
    }))
}
