use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::notifications::{NotificationSettingItem, SettingsLevel, setting_items};
use crate::http::handlers::telegram_account::bot_to_connect;
use crate::models::{
    AliasField, Language, NotificationChannel, NotificationSettings, TelegramAccount, TelegramConnection, Tenant, User,
    UserAlias,
};
use crate::notifications::available_channels;
use crate::tenancy::current_tenant_id;
use crate::two_factor;

#[derive(Serialize, schemars::JsonSchema)]
pub struct SettingsPageProps {
    pub title: String,
    /// Their own name and email, which they can change here.
    pub profile: SettingsProfile,
    /// Which notifications the person gets in this organization, and which they can change.
    pub notifications: Vec<NotificationSettingItem>,
    /// Their Telegram connection, while people can connect Telegram.
    pub telegram: Option<TelegramSettings>,
    /// Whether signing in asks for a code from their authenticator app.
    pub two_factor_enabled: bool,
    /// Why they should make new recovery codes, when they're running out.
    pub few_recovery_codes: Option<String>,
    /// Their name in each language the organization uses besides English; empty when it uses
    /// none, or outside an organization.
    pub aliases: Vec<AliasField>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SettingsProfile {
    pub name: String,
    pub email: String,
    /// The timezone they chose to read times in; `None` follows the organization's.
    pub timezone: Option<String>,
    /// The organization's timezone, which theirs follows when unset. `None` outside one.
    pub organization_timezone: Option<String>,
    /// Every timezone they may choose, by IANA name.
    pub timezones: Vec<String>,
}

/// Where the person's Telegram connection stands.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TelegramSettings {
    /// The bot, without the @.
    pub bot_username: String,
    /// `None` until they give their username.
    pub status: Option<TelegramConnection>,
    /// Their Telegram username, without the @.
    pub username: Option<String>,
    /// Opens the bot so pressing Start links it to this connection. Only before it's connected.
    pub start_url: Option<String>,
    /// Whether this organization sends notifications to Telegram. `None` outside an organization.
    pub organization_allows: Option<bool>,
}

/// The person's own profile, password, notification preferences and Telegram connection.
#[get(path = "/settings", group = Web, props = SettingsPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    let tenant = match current_tenant_id() {
        Some(tenant_id) => Some(Tenant::find_or_fail(tenant_id).await?),
        None => None,
    };
    let channels = available_channels(tenant.as_ref()).await?;
    let notifications = match &tenant {
        Some(tenant) => setting_items(
            &NotificationSettings::load(Some(tenant.id), &[user.id]).await?,
            SettingsLevel::Member(user.id),
            &channels,
        ),
        None => Vec::new(),
    };

    let aliases = match &tenant {
        Some(tenant) => AliasField::list(
            &Language::of_organization(tenant.id).await?,
            &UserAlias::of(user.id).await?,
        ),
        None => Vec::new(),
    };

    let telegram = match bot_to_connect().await? {
        Some(bot) => {
            let account = TelegramAccount::for_user(user.id).await?;
            let status = account.as_ref().map(TelegramAccount::status);
            Some(TelegramSettings {
                start_url: account
                    .as_ref()
                    .filter(|_| status != Some(TelegramConnection::Connected))
                    .map(|account| format!("https://t.me/{bot}?start={}", account.start_token)),
                username: account.map(|account| account.username),
                status,
                bot_username: bot,
                organization_allows: tenant
                    .as_ref()
                    .map(|_| channels.contains(&NotificationChannel::Telegram)),
            })
        }
        None => None,
    };

    Ok(inertia::render(
        "Settings/Index",
        SettingsPageProps {
            title: "Settings".to_string(),
            profile: SettingsProfile {
                name: user.name.clone(),
                email: user.email.clone(),
                timezone: user.timezone.clone(),
                organization_timezone: tenant.as_ref().map(|tenant| tenant.timezone.clone()),
                timezones: Tenant::timezones(),
            },
            notifications,
            telegram,
            two_factor_enabled: user.has_two_factor(),
            few_recovery_codes: two_factor::few_recovery_codes_warning(&user),
            aliases,
        },
    ))
}
