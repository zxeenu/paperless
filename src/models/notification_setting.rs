use laravel::Enum;
use laravel::auth::{Access, policy};
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::permission::allow_with;
use crate::models::{PermissionName, Tenant, User};

/// Everything Paperless notifies people about. Platform admins, organizations and members choose
/// which of these go out, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationType {
    /// A workflow reached a level the person signs in.
    SignatureRequested,
    /// Everyone approved a workflow the person started.
    WorkflowApproved,
    /// Someone rejected a workflow the person started.
    WorkflowRejected,
    /// The signed copy of a workflow the person started is ready to download.
    SignedCopyReady,
    /// Someone asked to recall a workflow, and the person may decide recall requests.
    RecallRequested,
    /// The person's request to recall a workflow was approved or refused.
    RecallDecided,
    /// A workflow the person signs in was recalled.
    WorkflowRecalled,
    /// A file the person started uploading never arrived, so it was removed.
    UploadFailed,
    /// An administrator cancelled a workflow the person started or signs in.
    WorkflowCancelled,
    /// The person was added to or removed from a running workflow's signatories, or someone
    /// changed the signatories of a workflow they started.
    SignatoriesChanged,
    /// A folder was given to the person, or a folder they owned was given to someone else.
    FolderOwnerChanged,
    /// Half of a level's SLA passed and the person, who signs in it, hasn't decided yet.
    SignatureReminder,
    /// The organization nears or reached a limit of its plan; to those who manage it.
    UsageWarning,
    /// A plan or top-up request was approved, declined or asked to pay; to those who manage the
    /// organization.
    RequestDecided,
    /// A transfer slip was approved or rejected, or an invoice marked paid.
    PaymentReviewed,
    /// An invoice was issued, is due soon, is overdue or was voided.
    Invoice,
    /// The plan's term ends soon and drops to Free or waits for its renewal's payment.
    TermEnding,
    /// A platform admin sent it to themself to check every channel and language. Not in [`Self::ALL`],
    /// so it's on no settings screen: settings don't apply to it.
    Test,
}

impl NotificationType {
    pub const ALL: [NotificationType; 17] = [
        NotificationType::SignatureRequested,
        NotificationType::WorkflowApproved,
        NotificationType::WorkflowRejected,
        NotificationType::SignedCopyReady,
        NotificationType::RecallRequested,
        NotificationType::RecallDecided,
        NotificationType::WorkflowRecalled,
        NotificationType::UploadFailed,
        NotificationType::WorkflowCancelled,
        NotificationType::SignatoriesChanged,
        NotificationType::FolderOwnerChanged,
        NotificationType::SignatureReminder,
        NotificationType::UsageWarning,
        NotificationType::RequestDecided,
        NotificationType::PaymentReviewed,
        NotificationType::Invoice,
        NotificationType::TermEnding,
    ];

    pub fn name(self) -> &'static str {
        match self {
            NotificationType::SignatureRequested => "signature_requested",
            NotificationType::WorkflowApproved => "workflow_approved",
            NotificationType::WorkflowRejected => "workflow_rejected",
            NotificationType::SignedCopyReady => "signed_copy_ready",
            NotificationType::RecallRequested => "recall_requested",
            NotificationType::RecallDecided => "recall_decided",
            NotificationType::WorkflowRecalled => "workflow_recalled",
            NotificationType::UploadFailed => "upload_failed",
            NotificationType::WorkflowCancelled => "workflow_cancelled",
            NotificationType::SignatoriesChanged => "signatories_changed",
            NotificationType::FolderOwnerChanged => "folder_owner_changed",
            NotificationType::SignatureReminder => "signature_reminder",
            NotificationType::UsageWarning => "usage_warning",
            NotificationType::RequestDecided => "request_decided",
            NotificationType::PaymentReviewed => "payment_reviewed",
            NotificationType::Invoice => "invoice",
            NotificationType::TermEnding => "term_ending",
            NotificationType::Test => "test",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            NotificationType::SignatureRequested => "Your signature is needed",
            NotificationType::WorkflowApproved => "Workflow approved",
            NotificationType::WorkflowRejected => "Workflow rejected",
            NotificationType::SignedCopyReady => "Signed copy ready",
            NotificationType::RecallRequested => "A recall needs a decision",
            NotificationType::RecallDecided => "Your recall was decided",
            NotificationType::WorkflowRecalled => "Workflow recalled",
            NotificationType::UploadFailed => "Upload failed",
            NotificationType::WorkflowCancelled => "Workflow cancelled",
            NotificationType::SignatoriesChanged => "Signatories changed",
            NotificationType::FolderOwnerChanged => "Folder owner changed",
            NotificationType::SignatureReminder => "Your signature is still needed",
            NotificationType::UsageWarning => "Plan limit nearly reached",
            NotificationType::RequestDecided => "Plan request decided",
            NotificationType::PaymentReviewed => "Payment reviewed",
            NotificationType::Invoice => "Invoices",
            NotificationType::TermEnding => "Plan ending",
            NotificationType::Test => "Test notification",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            NotificationType::SignatureRequested => "A workflow reached a level you sign in.",
            NotificationType::WorkflowApproved => "Everyone approved a workflow you started.",
            NotificationType::WorkflowRejected => "Someone rejected a workflow you started.",
            NotificationType::SignedCopyReady => "The signed copy of a workflow you started is ready.",
            NotificationType::RecallRequested => {
                "Someone asked to recall a workflow, and you may approve or refuse recall requests."
            }
            NotificationType::RecallDecided => "Your request to recall a workflow was approved or refused.",
            NotificationType::WorkflowRecalled => "A workflow you sign in was recalled before it finished.",
            NotificationType::UploadFailed => "A file you started uploading never arrived, so it was removed.",
            NotificationType::WorkflowCancelled => {
                "An administrator cancelled a workflow you started or sign in, before it finished."
            }
            NotificationType::SignatoriesChanged => {
                "You were added to or removed from a running workflow, or someone changed who signs a workflow you started."
            }
            NotificationType::FolderOwnerChanged => {
                "A folder was given to you, or a folder you owned was given to someone else."
            }
            NotificationType::SignatureReminder => {
                "Half of the time to sign a level you sign in has passed, and you haven't approved or rejected yet."
            }
            NotificationType::UsageWarning => {
                "Your organization has used 80% or all of its plan's seats, storage or workflows this term."
            }
            NotificationType::RequestDecided => {
                "A platform admin approved or declined your organization's plan or top-up request, or asked for payment."
            }
            NotificationType::PaymentReviewed => {
                "A transfer slip your organization sent was approved or rejected, or an invoice was marked paid."
            }
            NotificationType::Invoice => {
                "An invoice was issued to your organization, is due soon, is overdue or was voided."
            }
            NotificationType::TermEnding => {
                "Your organization's plan ends soon and moves to the free plan, or its renewal still needs paying."
            }
            NotificationType::Test => "A test you sent yourself from the platform's Notifications page.",
        }
    }

    /// The channels it can go out on.
    pub fn channels(self) -> &'static [NotificationChannel] {
        &NotificationChannel::ALL
    }

    /// Whether it goes out on `channel` where nobody chose. Everything reaches the inbox; email
    /// is for what needs the person or what they'd act on; Telegram only for what needs them soon.
    pub fn on_by_default(self, channel: NotificationChannel) -> bool {
        use NotificationType::*;

        match channel {
            NotificationChannel::InApp => true,
            // The signed copy follows straight after an approval, so that email says it.
            NotificationChannel::Email => matches!(
                self,
                SignatureRequested
                    | SignatureReminder
                    | WorkflowRejected
                    | SignedCopyReady
                    | RecallRequested
                    | RecallDecided
                    | WorkflowCancelled
                    | SignatoriesChanged
                    | FolderOwnerChanged
                    | UsageWarning
                    | RequestDecided
                    | PaymentReviewed
                    | Invoice
                    | TermEnding
            ),
            NotificationChannel::Telegram => {
                matches!(
                    self,
                    SignatureRequested | SignatureReminder | RecallRequested | WorkflowRejected
                )
            }
        }
    }
}

/// Where a notification goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationChannel {
    /// The inbox behind the bell, pushed to open tabs as it arrives.
    InApp,
    Email,
    /// A message from the bot, for people who connected Telegram, in organizations that opted in.
    Telegram,
}

impl NotificationChannel {
    pub const ALL: [NotificationChannel; 3] = [
        NotificationChannel::InApp,
        NotificationChannel::Email,
        NotificationChannel::Telegram,
    ];

    pub fn name(self) -> &'static str {
        match self {
            NotificationChannel::InApp => "in_app",
            NotificationChannel::Email => "email",
            NotificationChannel::Telegram => "telegram",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|channel| channel.name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            NotificationChannel::InApp => "In app",
            NotificationChannel::Email => "Email",
            NotificationChannel::Telegram => "Telegram",
        }
    }
}

/// Which level's setting decided whether a notification goes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SettingLevel {
    /// Nobody chose: Paperless's default for that notification and channel applies, and every
    /// level may change it.
    Default,
    Platform,
    Organization,
    User,
}

/// A platform or organization setting: on or off, and whether the level below may change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub enabled: bool,
    pub overridable: bool,
}

impl Rule {
    /// What applies where nobody chose: the notification's default on that channel, and every
    /// level below may change it.
    pub fn default_for(r#type: NotificationType, channel: NotificationChannel) -> Rule {
        Rule {
            enabled: r#type.on_by_default(channel),
            overridable: true,
        }
    }
}

/// Whether a notification goes out, and which level decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Resolved {
    pub enabled: bool,
    pub decided_by: SettingLevel,
}

/// Walks down from the platform, starting from `default` where nobody chose. A level that doesn't let the one below change the setting
/// decides it; otherwise the lowest level that chose wins. Choices below a level that stopped
/// allowing changes are kept, just ignored, so they apply again if it allows changes again.
pub fn resolve(default: bool, platform: Option<Rule>, tenant: Option<Rule>, user: Option<bool>) -> Resolved {
    let mut resolved = Resolved {
        enabled: default,
        decided_by: SettingLevel::Default,
    };

    if let Some(platform) = platform {
        resolved = Resolved {
            enabled: platform.enabled,
            decided_by: SettingLevel::Platform,
        };
        if !platform.overridable {
            return resolved;
        }
    }

    if let Some(tenant) = tenant {
        resolved = Resolved {
            enabled: tenant.enabled,
            decided_by: SettingLevel::Organization,
        };
        if !tenant.overridable {
            return resolved;
        }
    }

    if let Some(enabled) = user {
        resolved = Resolved {
            enabled,
            decided_by: SettingLevel::User,
        };
    }

    resolved
}

/// The platform's setting for one notification on one channel.
#[model]
pub struct PlatformNotificationSetting {
    pub id: uuid::Uuid,
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub enabled: bool,
    /// Whether organizations may change it.
    pub overridable: bool,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// An organization's setting for one notification on one channel.
#[tenant_owned]
#[model]
pub struct TenantNotificationSetting {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub enabled: bool,
    /// Whether its members may change it.
    pub overridable: bool,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

/// A member's choice for one notification on one channel, in one organization.
#[tenant_owned]
#[model]
pub struct UserNotificationSetting {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub enabled: bool,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

impl PlatformNotificationSetting {
    pub async fn set(
        r#type: NotificationType,
        channel: NotificationChannel,
        rule: Rule,
        by_user_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        PlatformNotificationSetting::update_or_create(
            PlatformNotificationSetting::r#type.eq(r#type) & PlatformNotificationSetting::channel.eq(channel),
            create!(PlatformNotificationSetting {
                enabled: rule.enabled,
                overridable: rule.overridable,
                updated_by_user_id: Some(by_user_id),
                ..
            }),
        )
        .await?;

        Ok(())
    }

    pub async fn reset(r#type: NotificationType, channel: NotificationChannel) -> laravel::Result<()> {
        PlatformNotificationSetting::query()
            .filter(PlatformNotificationSetting::r#type.eq(r#type) & PlatformNotificationSetting::channel.eq(channel))
            .delete()
            .await?;

        Ok(())
    }
}

impl TenantNotificationSetting {
    pub async fn set(
        tenant_id: uuid::Uuid,
        r#type: NotificationType,
        channel: NotificationChannel,
        rule: Rule,
        by_user_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        TenantNotificationSetting::update_or_create(
            TenantNotificationSetting::tenant_id.eq(tenant_id)
                & TenantNotificationSetting::r#type.eq(r#type)
                & TenantNotificationSetting::channel.eq(channel),
            create!(TenantNotificationSetting {
                enabled: rule.enabled,
                overridable: rule.overridable,
                updated_by_user_id: Some(by_user_id),
                ..
            }),
        )
        .await?;

        Ok(())
    }

    pub async fn reset(
        tenant_id: uuid::Uuid,
        r#type: NotificationType,
        channel: NotificationChannel,
    ) -> laravel::Result<()> {
        TenantNotificationSetting::scoped(tenant_id)
            .filter(TenantNotificationSetting::r#type.eq(r#type) & TenantNotificationSetting::channel.eq(channel))
            .delete()
            .await?;

        Ok(())
    }
}

impl UserNotificationSetting {
    pub async fn set(
        tenant_id: uuid::Uuid,
        user_id: uuid::Uuid,
        r#type: NotificationType,
        channel: NotificationChannel,
        enabled: bool,
    ) -> laravel::Result<()> {
        UserNotificationSetting::update_or_create(
            UserNotificationSetting::tenant_id.eq(tenant_id)
                & UserNotificationSetting::user_id.eq(user_id)
                & UserNotificationSetting::r#type.eq(r#type)
                & UserNotificationSetting::channel.eq(channel),
            create!(UserNotificationSetting { enabled: enabled, .. }),
        )
        .await?;

        Ok(())
    }

    pub async fn reset(
        tenant_id: uuid::Uuid,
        user_id: uuid::Uuid,
        r#type: NotificationType,
        channel: NotificationChannel,
    ) -> laravel::Result<()> {
        UserNotificationSetting::scoped(tenant_id)
            .filter(
                UserNotificationSetting::user_id.eq(user_id)
                    & UserNotificationSetting::r#type.eq(r#type)
                    & UserNotificationSetting::channel.eq(channel),
            )
            .delete()
            .await?;

        Ok(())
    }
}

/// The settings that apply in one organization, loaded at once, for some of its members (or none,
/// for the organization's own page).
pub struct NotificationSettings {
    platform: Vec<PlatformNotificationSetting>,
    tenant: Vec<TenantNotificationSetting>,
    user: Vec<UserNotificationSetting>,
}

impl NotificationSettings {
    pub async fn load(tenant_id: Option<uuid::Uuid>, user_ids: &[uuid::Uuid]) -> laravel::Result<Self> {
        let platform = PlatformNotificationSetting::query().get().await?;
        let (tenant, user) = match tenant_id {
            Some(tenant_id) => (
                TenantNotificationSetting::scoped(tenant_id).get().await?,
                UserNotificationSetting::scoped(tenant_id)
                    .filter(UserNotificationSetting::user_id.is_in(user_ids))
                    .get()
                    .await?,
            ),
            None => (Vec::new(), Vec::new()),
        };

        Ok(Self { platform, tenant, user })
    }

    pub fn platform_rule(&self, r#type: NotificationType, channel: NotificationChannel) -> Option<Rule> {
        self.platform
            .iter()
            .find(|setting| setting.r#type == r#type && setting.channel == channel)
            .map(|setting| Rule {
                enabled: setting.enabled,
                overridable: setting.overridable,
            })
    }

    pub fn tenant_rule(&self, r#type: NotificationType, channel: NotificationChannel) -> Option<Rule> {
        self.tenant
            .iter()
            .find(|setting| setting.r#type == r#type && setting.channel == channel)
            .map(|setting| Rule {
                enabled: setting.enabled,
                overridable: setting.overridable,
            })
    }

    pub fn user_choice(
        &self,
        user_id: uuid::Uuid,
        r#type: NotificationType,
        channel: NotificationChannel,
    ) -> Option<bool> {
        self.user
            .iter()
            .find(|setting| setting.user_id == user_id && setting.r#type == r#type && setting.channel == channel)
            .map(|setting| setting.enabled)
    }

    /// Whether the notification goes to `user_id` on `channel`.
    pub fn for_user(&self, user_id: uuid::Uuid, r#type: NotificationType, channel: NotificationChannel) -> Resolved {
        resolve(
            r#type.on_by_default(channel),
            self.platform_rule(r#type, channel),
            self.tenant_rule(r#type, channel),
            self.user_choice(user_id, r#type, channel),
        )
    }

    /// What the organization's members get when they haven't chosen.
    pub fn for_organization(&self, r#type: NotificationType, channel: NotificationChannel) -> Resolved {
        resolve(
            r#type.on_by_default(channel),
            self.platform_rule(r#type, channel),
            self.tenant_rule(r#type, channel),
            None,
        )
    }

    /// Whether organizations may change the setting.
    pub fn organization_may_change(&self, r#type: NotificationType, channel: NotificationChannel) -> bool {
        self.platform_rule(r#type, channel).is_none_or(|rule| rule.overridable)
    }

    /// Whether members may change the setting.
    pub fn member_may_change(&self, r#type: NotificationType, channel: NotificationChannel) -> bool {
        self.organization_may_change(r#type, channel)
            && self.tenant_rule(r#type, channel).is_none_or(|rule| rule.overridable)
    }
}

/// Who may change the organization's notification settings and see what it sent.
pub struct NotificationSettingPolicy;

#[policy]
impl NotificationSettingPolicy {
    pub async fn manage(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ManageNotifications,
            "settings.notAllowedToManageNotifications",
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Rule = Rule {
        enabled: true,
        overridable: true,
    };
    const OFF: Rule = Rule {
        enabled: false,
        overridable: true,
    };
    const ALWAYS: Rule = Rule {
        enabled: true,
        overridable: false,
    };
    const NEVER: Rule = Rule {
        enabled: false,
        overridable: false,
    };

    fn decided(enabled: bool, decided_by: SettingLevel) -> Resolved {
        Resolved { enabled, decided_by }
    }

    #[test]
    fn everything_is_on_until_someone_chooses() {
        assert_eq!(resolve(true, None, None, None), decided(true, SettingLevel::Default));
    }

    #[test]
    fn the_lowest_level_that_chose_wins_while_changes_are_allowed() {
        assert_eq!(
            resolve(true, Some(OFF), None, None),
            decided(false, SettingLevel::Platform)
        );
        assert_eq!(
            resolve(true, Some(OFF), Some(ON), None),
            decided(true, SettingLevel::Organization)
        );
        assert_eq!(
            resolve(true, Some(ON), Some(OFF), Some(true)),
            decided(true, SettingLevel::User)
        );
        assert_eq!(
            resolve(true, None, None, Some(false)),
            decided(false, SettingLevel::User)
        );
    }

    #[test]
    fn a_level_that_allows_no_changes_decides() {
        assert_eq!(
            resolve(true, Some(NEVER), Some(ON), Some(true)),
            decided(false, SettingLevel::Platform)
        );
        assert_eq!(
            resolve(true, Some(ALWAYS), Some(OFF), Some(false)),
            decided(true, SettingLevel::Platform)
        );
        assert_eq!(
            resolve(true, Some(ON), Some(ALWAYS), Some(false)),
            decided(true, SettingLevel::Organization)
        );
        assert_eq!(
            resolve(true, None, Some(NEVER), Some(true)),
            decided(false, SettingLevel::Organization)
        );
    }
}
