//! Switches flipped at runtime, without a deploy: from the platform admin's Features page, or
//! `laravel feature:enable <name>`. Every switch is recorded as a [`FeatureChange`].

use laravel::db::sqlx::types::uuid;
use laravel::feature::{self, AnyFlag, HasFeatures as _, flag};
use laravel::model::create;

use crate::models::{FeatureChange, Tenant};

/// Self-service sign-up: anyone may create an account and an organization from the landing page
/// on the platform domain. Platform only.
#[flag]
pub fn registration() -> bool {
    false
}

/// Fills in the platform domain's sign-in form with the account in the platform's
/// `sign_in_prefill_*` settings, in every environment alike. Platform only. `demo:users` points it at a demo
/// organization admin.
#[flag]
pub fn sign_in_prefill() -> bool {
    false
}

/// Names this server in every Telegram message, by the `telegram_server_name` platform setting or
/// else its domain, and marks it 🟡: for a
/// server that runs in production mode but isn't production, such as staging, sharing a bot or
/// group with it. Platform only.
#[flag]
pub fn telegram_server_name() -> bool {
    false
}

/// The Telegram integration as a whole. Platform only: while it's off nothing is sent to Telegram
/// at all. It only ever stops sending; turning it on opts no organization in.
#[flag]
pub fn telegram() -> bool {
    false
}

/// The platform's heartbeat and alerts in the Telegram ops group. Platform only: it never sends
/// anything to organizations or their members.
#[flag]
pub fn ops_telegram() -> bool {
    false
}

/// Whether an organization's members may get their notifications in Telegram. Each organization
/// opts in on its own, the one running the platform included; no platform switch overrides it.
#[flag]
pub fn telegram_notifications(_tenant: &Tenant) -> bool {
    false
}

/// The signed copy's audit trail typeset with Typst, in the organization's audit-trail languages
/// (`audit_trail.mode`), instead of drawn in English. On for every organization; platform admins
/// can turn it off for one, and the drawn trail stays for that.
#[flag]
pub fn typst_audit_trail(_tenant: &Tenant) -> bool {
    true
}

/// Plans and billing: limits on seats, storage and workflows, and the pages to request and pay
/// for plans. Platform only. Off, as on-premises deployments leave it, nothing is limited and no
/// billing appears; organizations' terms are still kept, so turning it on works at once.
#[flag]
pub fn billing() -> bool {
    false
}

/// How a feature is shown to platform admins.
pub struct About {
    pub label: String,
    pub description: Option<&'static str>,
}

/// The label and description for the flag with this stored name.
pub fn about(name: &str) -> About {
    let (label, description) = match name {
        "registration" => (
            "Self-service sign-up",
            "Anyone can create an account and an organization from the landing page on the platform domain. Leave it off where organizations are set up by a platform admin.",
        ),
        "sign_in_prefill" => (
            "Prefilled sign-in",
            "Fills in the sign-in page on the platform domain with the email and password from Platform settings, in every environment alike. Organizations' sign-in pages are never filled in. Anyone who opens a sign-in page sees them: on a server, use a throwaway account, never a platform admin.",
        ),
        "telegram_server_name" => (
            "Server name in Telegram",
            "Adds this server's name (the “Server name in Telegram” platform setting, or else its address) to every Telegram message and marks it 🟡, to tell servers apart when they share a bot or group. Switch it on for staging, which runs in production mode, and leave it off on production.",
        ),
        "telegram" => (
            "Telegram",
            "The Telegram integration as a whole. While it's off, nothing is sent to Telegram: no ops reports and no notifications. Turning it on doesn't opt any organization in; each still decides for itself.",
        ),
        "ops_telegram" => (
            "Ops reports on Telegram",
            "The platform's daily heartbeat and alerts, posted to the ops group. Platform only: it never sends anything to organizations or their members. Needs Telegram on, and the bot and group set up in the server's settings.",
        ),
        "telegram_notifications" => (
            "Telegram notifications",
            "Lets the organization's members get their notifications in Telegram. Each organization opts in on its own, the one running the platform included. Members connect Telegram under Settings, then choose which notifications go there; it also needs the platform's Telegram switch on.",
        ),
        "billing" => (
            "Plans and billing",
            "Holds organizations to their plan's seats, storage and workflows, and shows plans, requests and invoices. Leave it off where every organization may use as much as it likes, such as an on-premises server.",
        ),
        "typst_audit_trail" => (
            "Typeset audit trail",
            "Typesets the audit trail at the end of the organization's signed copies, in the languages its audit-trail setting chooses: English, another language it uses such as Dhivehi, or both as two separate trails. On by default. Off, the trail is drawn the older way, in English only, whatever the setting says. Signed copies already made don't change.",
        ),
        _ => {
            return About {
                label: name.to_string(),
                description: None,
            };
        }
    };

    About {
        label: label.to_string(),
        description: Some(description),
    }
}

/// Turns a flag on or off, app-wide or for one organization, and records who did it (`None` from
/// the console). The caller checks the flag is for that scope.
pub async fn switch(
    flag: AnyFlag,
    tenant: Option<&Tenant>,
    active: bool,
    by_user_id: Option<uuid::Uuid>,
) -> laravel::Result<()> {
    let name = flag.name().to_string();

    match (tenant, active) {
        (Some(tenant), true) => tenant.features().activate(flag).await?,
        (Some(tenant), false) => tenant.features().deactivate(flag).await?,
        (None, true) => feature::activate(flag).await?,
        (None, false) => feature::deactivate(flag).await?,
    }

    create!(FeatureChange {
        feature: name,
        tenant_id: tenant.map(|tenant| tenant.id),
        active: active,
        changed_by_user_id: by_user_id,
    })
    .await?;

    Ok(())
}
