use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;
use crate::tenancy::current_tenant_id;
use laravel::auth::Access;

/// Everything a role or a direct grant can allow. The `permissions` table mirrors this list;
/// the `permissions` seeder keeps it in step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
pub enum PermissionName {
    #[serde(rename = "workflows.start")]
    StartWorkflows,
    #[serde(rename = "users.view")]
    ViewUsers,
    #[serde(rename = "users.manage")]
    ManageUsers,
    #[serde(rename = "users.impersonate")]
    ImpersonateUsers,
    #[serde(rename = "documents.download_any")]
    DownloadAnyDocument,
    #[serde(rename = "roles.manage")]
    ManageRoles,
    #[serde(rename = "users.manage_access")]
    ManageAccess,
    #[serde(rename = "organization.manage")]
    ManageOrganization,
    #[serde(rename = "documents.view_any")]
    ViewAnyDocument,
    #[serde(rename = "workflows.view_any")]
    ViewAnyWorkflow,
    #[serde(rename = "workflows.discard_any_draft")]
    DiscardAnyDraft,
    #[serde(rename = "workflows.decide_recalls")]
    DecideRecalls,
    #[serde(rename = "workflows.cancel_any")]
    CancelAnyWorkflow,
    #[serde(rename = "workflows.ongoing.change_signatories")]
    ChangeOngoingSignatories,
    #[serde(rename = "impersonation_logs.view")]
    ViewImpersonationLogs,
    #[serde(rename = "electronic_signatures.retry")]
    RetrySigning,
    #[serde(rename = "notifications.manage")]
    ManageNotifications,
    #[serde(rename = "groups.manage")]
    ManageGroups,
    #[serde(rename = "folders.share_organization")]
    ShareFoldersWithOrganization,
    #[serde(rename = "folders.reassign")]
    ReassignFolders,
}

impl PermissionName {
    pub const ALL: [PermissionName; 20] = [
        PermissionName::StartWorkflows,
        PermissionName::ViewUsers,
        PermissionName::ManageUsers,
        PermissionName::ImpersonateUsers,
        PermissionName::DownloadAnyDocument,
        PermissionName::ManageRoles,
        PermissionName::ManageAccess,
        PermissionName::ManageOrganization,
        PermissionName::ViewAnyDocument,
        PermissionName::ViewAnyWorkflow,
        PermissionName::DiscardAnyDraft,
        PermissionName::DecideRecalls,
        PermissionName::ViewImpersonationLogs,
        PermissionName::RetrySigning,
        PermissionName::ManageNotifications,
        PermissionName::ManageGroups,
        PermissionName::ShareFoldersWithOrganization,
        PermissionName::ReassignFolders,
        PermissionName::CancelAnyWorkflow,
        PermissionName::ChangeOngoingSignatories,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PermissionName::StartWorkflows => "Start workflows",
            PermissionName::ViewUsers => "View users",
            PermissionName::ManageUsers => "Manage users",
            PermissionName::ImpersonateUsers => "Impersonate users",
            PermissionName::DownloadAnyDocument => "Download any document",
            PermissionName::ManageRoles => "Manage roles",
            PermissionName::ManageAccess => "Manage user access",
            PermissionName::ManageOrganization => "Manage organization",
            PermissionName::ViewAnyDocument => "View all documents",
            PermissionName::ViewAnyWorkflow => "View all workflows",
            PermissionName::DiscardAnyDraft => "Discard any draft workflow",
            PermissionName::DecideRecalls => "Decide recall requests",
            PermissionName::CancelAnyWorkflow => "Cancel any running workflow",
            PermissionName::ChangeOngoingSignatories => "Change signatories of running workflows",
            PermissionName::ViewImpersonationLogs => "View impersonation logs",
            PermissionName::RetrySigning => "Retry signed copies",
            PermissionName::ManageNotifications => "Manage notifications",
            PermissionName::ManageGroups => "Manage groups",
            PermissionName::ShareFoldersWithOrganization => "Share folders with the organization",
            PermissionName::ReassignFolders => "Reassign folders",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PermissionName::StartWorkflows => {
                "Start a workflow on any document they can see, not only their own uploads."
            }
            PermissionName::ViewUsers => "See the organization's users.",
            PermissionName::ManageUsers => "Add people to the organization and remove them.",
            PermissionName::ImpersonateUsers => "Sign in as another member to see what they see.",
            PermissionName::DownloadAnyDocument => "Download any document, not only ones they're involved with.",
            PermissionName::ManageRoles => "Create, change and deactivate roles and the permissions they grant.",
            PermissionName::ManageAccess => "Assign roles and permissions to users, with or without an expiry.",
            PermissionName::ManageOrganization => "Change the organization's details, such as its logo.",
            PermissionName::ViewAnyDocument => "See every document in the organization and who uploaded it.",
            PermissionName::ViewAnyWorkflow => {
                "See every workflow in the organization, who started it, and its approvals."
            }
            PermissionName::DiscardAnyDraft => {
                "Discard any draft workflow that hasn't been started, not only ones they created."
            }
            PermissionName::DecideRecalls => {
                "Approve or refuse requests to recall a running workflow, where the organization requires approval."
            }
            PermissionName::CancelAnyWorkflow => {
                "Stop any running workflow someone else started, with a reason its creator and signatories are told. Creators recall their own instead."
            }
            PermissionName::ChangeOngoingSignatories => {
                "Remove signatories who haven't decided from any running workflow, add members to its unfinished levels, and place the new signatories' boxes. Decisions already made never change."
            }
            PermissionName::RetrySigning => {
                "Make an approved workflow's signed copy again when it wasn't made, on any workflow."
            }
            PermissionName::ViewImpersonationLogs => {
                "See every request made in the organization while someone was impersonating a member."
            }
            PermissionName::ManageNotifications => {
                "Choose which notifications the organization's members get, and whether they can change that, and see what was sent."
            }
            PermissionName::ManageGroups => {
                "Create groups, choose their members, and choose who may share folders with each group. They may share with any group themselves."
            }
            PermissionName::ShareFoldersWithOrganization => {
                "Make their folders visible to everyone in the organization."
            }
            PermissionName::ReassignFolders => {
                "See every folder in the organization and its history, and give any folder a new owner, such as when its owner leaves."
            }
        }
    }
}

/// Where a role assignment or direct grant stands, for showing to admins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GrantStatus {
    Active,
    Expired,
    Deactivated,
    /// Otherwise active, but the organization isn't allowed the permission, so it grants nothing.
    NotAllowed,
}

impl GrantStatus {
    pub fn of(deactivated_at: Option<&Timestamp>, expires_at: Option<&Timestamp>) -> Self {
        if deactivated_at.is_some() {
            GrantStatus::Deactivated
        } else if expires_at.is_some_and(|expires_at| *expires_at <= laravel::now().timestamp()) {
            GrantStatus::Expired
        } else {
            GrantStatus::Active
        }
    }

    /// The status, demoted to [`GrantStatus::NotAllowed`] when an active grant's permission isn't
    /// one the organization may use.
    pub fn unless_disallowed(self, allowed: bool) -> Self {
        match self {
            GrantStatus::Active if !allowed => GrantStatus::NotAllowed,
            status => status,
        }
    }
}

/// Allows a user who holds `permission` in the current tenant, and denies everyone else with the
/// message at the `denial` key.
pub(crate) async fn allow_with(
    user: &User,
    permission: PermissionName,
    denial: &'static str,
) -> laravel::Result<Access> {
    let allowed = match current_tenant_id() {
        Some(tenant_id) => user.has_permission(tenant_id, permission).await?,
        None => false,
    };

    Ok(allow_if(allowed, denial))
}

/// Allows when `allowed`, and denies with the message at the `denial` key otherwise.
pub(crate) fn allow_if(allowed: bool, denial: &'static str) -> Access {
    if allowed {
        Access::allow()
    } else {
        Access::deny(crate::i18n::translate(crate::i18n::current(), denial, &[]))
    }
}

/// Allows platform admins only, and denies everyone else with the message at the `denial` key.
pub(crate) fn platform_admin_only(user: &User, denial: &'static str) -> Access {
    allow_if(user.is_platform_admin(), denial)
}

#[model]
pub struct Permission {
    pub id: uuid::Uuid,
    pub name: PermissionName,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Permission)]
pub struct PermissionFactory;

impl PermissionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Permission> {
        create!(Permission {
            name: PermissionName::StartWorkflows,
        })
    }

    pub fn named(self, name: PermissionName) -> Self {
        self.state(move |permission, _| permission.name(name))
    }
}
