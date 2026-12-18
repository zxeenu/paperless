//! Two-factor sign-in with an authenticator app (TOTP, RFC 6238), and recovery codes for when the
//! app is lost.
//!
//! Signing in with two-factor on is two steps. The password step checks the password without
//! signing in, and keeps who is signing in in the session ([`start_challenge`]); the challenge step
//! takes a code and only then signs them in. Who must have it is [`required`].

use laravel::auth::RememberToken;
use laravel::db::sqlx::types::uuid;
use laravel::db::{self, col};
use laravel::mail::{self, Mailable};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use qrcode::QrCode;
use qrcode::render::svg;
use sha2::{Digest, Sha256};
use totp_rs::{Builder, Secret, Totp};

use crate::models::{
    ConfigKey, DynamicPlatformConfig, DynamicTenantConfig, IdentityConfirmation, PermissionName, User, UserLog,
};

/// Who is between the password and the code, how long ago, and whether to remember them.
const PENDING_USER: &str = "two_factor.user_id";
const PENDING_SINCE: &str = "two_factor.since";
const PENDING_REMEMBER: &str = "two_factor.remember";

/// How long after the password the code may still be entered.
const PENDING_FOR_SECONDS: i64 = 10 * 60;

/// Who last confirmed it was them before deciding on a workflow, when, and how.
const CONFIRMED_USER: &str = "identity.user_id";
const CONFIRMED_SINCE: &str = "identity.since";
const CONFIRMED_WITH: &str = "identity.with";

/// How long one confirmation covers further decisions, so signing several documents in a row
/// asks once.
const CONFIRMED_FOR_SECONDS: i64 = 5 * 60;

/// How many recovery codes a person gets at a time.
pub const RECOVERY_CODE_COUNT: usize = 10;

/// What the authenticator app shows the account as.
const ISSUER: &str = "Paperless";

/// Permissions that change who can do what, act as someone else, or stop other people's work.
/// Anyone holding one in an organization needs two-factor there, whatever the organization chose.
pub const PRIVILEGED: [PermissionName; 7] = [
    PermissionName::ManageUsers,
    PermissionName::ManageAccess,
    PermissionName::ImpersonateUsers,
    PermissionName::ManageRoles,
    PermissionName::ManageOrganization,
    PermissionName::CancelAnyWorkflow,
    PermissionName::ChangeOngoingSignatories,
];

/// Whether `user` must have two-factor on to carry on in `tenant_id` (or on the platform, without
/// one): always for platform admins, for anyone holding a [`PRIVILEGED`] permission there, and
/// for everyone where the organization requires it.
pub async fn required(user: &User, tenant_id: Option<uuid::Uuid>) -> laravel::Result<bool> {
    if is_exempt(user).await? {
        return Ok(false);
    }
    if user.is_platform_admin() {
        return Ok(true);
    }
    let Some(tenant_id) = tenant_id else {
        return Ok(false);
    };
    if DynamicTenantConfig::flag(tenant_id, ConfigKey::RequireTwoFactor).await? {
        return Ok(true);
    }

    let held = user.held_permissions(tenant_id).await?;
    Ok(PRIVILEGED.iter().any(|permission| held.contains(permission)))
}

/// Whether the platform exempts this account from two-factor sign-in
/// (`two_factor_exempt_emails`): a shared account, such as a demo whose password is public, where
/// a code would guard nothing and whoever set one up would lock everyone else out.
pub async fn is_exempt(user: &User) -> laravel::Result<bool> {
    DynamicPlatformConfig::exempt_from_two_factor(&user.email).await
}

/// A new authenticator secret, in base32.
pub fn new_secret() -> String {
    Secret::generate().to_base32()
}

fn totp(secret: &str, email: &str) -> laravel::Result<Totp> {
    let secret = Secret::try_from_base32(secret)
        .map_err(|error| laravel::Error::msg(format!("bad two-factor secret: {error}")))?;

    Builder::new()
        .with_secret(secret)
        .with_issuer(Some(ISSUER))
        // The account name can't hold a colon; an email never does.
        .with_account_name(email.replace(':', ""))
        .build()
        .map_err(|error| laravel::Error::msg(format!("two-factor setup failed: {error}")))
}

/// The `otpauth://` link an authenticator app reads, and the same as a QR code (SVG).
pub fn setup_link(secret: &str, email: &str) -> laravel::Result<(String, String)> {
    let link = totp(secret, email)?
        .to_url()
        .map_err(|error| laravel::Error::msg(format!("two-factor link failed: {error}")))?;
    let qr = QrCode::new(link.as_bytes())
        .map_err(|error| laravel::Error::msg(format!("two-factor QR code failed: {error}")))?
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .build();

    Ok((link, qr))
}

/// The time step `code` matches for `secret` now, if any; one step either side is allowed for
/// a clock that's a little off.
fn matching_step(secret: &str, email: &str, code: &str) -> laravel::Result<Option<i64>> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let now = laravel::now().timestamp().as_second().max(0) as u64;

    Ok(totp(secret, email)?.check(&code, now).map(|step| step as i64))
}

/// Checks a code against the app being set up (not yet confirmed). Returns its step.
pub fn check_setup_code(user: &User, code: &str) -> laravel::Result<Option<i64>> {
    match user.two_factor_secret.as_deref() {
        Some(secret) => matching_step(secret, &user.email, code),
        None => Ok(None),
    }
}

/// Checks a code from the person's authenticator app, accepting each time step only once.
pub async fn use_code(user: &mut User, code: &str) -> laravel::Result<bool> {
    let Some(secret) = user.two_factor_secret.as_deref().cloned() else {
        return Ok(false);
    };
    let Some(step) = matching_step(&secret, &user.email, code)? else {
        return Ok(false);
    };
    // A code already used, or an older one, is refused: someone who saw it can't reuse it. Checked
    // as it's saved, so of two requests sending the same code at once, only one is accepted.
    let accepted = User::query()
        .filter(User::id.eq(user.id) & (User::two_factor_last_step.is_null() | User::two_factor_last_step.lt(step)))
        .update()
        .two_factor_last_step(Some(step))
        .await?;

    Ok(accepted > 0)
}

/// Checks a recovery code and, if it's one of theirs, uses it up. The row is locked meanwhile, so
/// two requests at once can't both use one code.
pub async fn use_recovery_code(user: &mut User, code: &str) -> laravel::Result<bool> {
    let hashed = hash_recovery_code(code);
    let updated = db::transaction(async |_| {
        let mut user = User::query().lock_for_update().find_or_fail(user.id).await?;
        let codes = user.two_factor_recovery_codes.as_deref().cloned().unwrap_or_default();
        if !codes.contains(&hashed) {
            return Ok(None);
        }

        let left: Vec<String> = codes.into_iter().filter(|code| *code != hashed).collect();
        user.update().two_factor_recovery_codes(Some(left)).await?;
        Ok(Some(user))
    })
    .await?;

    let Some(updated) = updated else {
        return Ok(false);
    };
    *user = updated;
    Ok(true)
}

/// How many recovery codes the person has left.
pub fn recovery_codes_left(user: &User) -> usize {
    user.two_factor_recovery_codes.as_deref().map_or(0, Vec::len)
}

/// With this many recovery codes left, or fewer, people are told to make new ones.
pub const FEW_RECOVERY_CODES: usize = 2;

/// Why the person should make new recovery codes, when they're running out: losing their phone
/// with none left would lock them out.
pub fn few_recovery_codes_warning(user: &User) -> Option<String> {
    let left = recovery_codes_left(user);
    (user.has_two_factor() && left <= FEW_RECOVERY_CODES).then(|| {
        let codes = match left {
            0 => "no recovery codes".to_string(),
            1 => "1 recovery code".to_string(),
            n => format!("{n} recovery codes"),
        };
        format!(
            "You have {codes} left. Make new ones under Settings → Security, so losing your phone doesn't lock you out."
        )
    })
}

/// New recovery codes, such as `k3v9q-2xm7p`: the codes to show once, and their hashes to store.
pub fn new_recovery_codes() -> (Vec<String>, Vec<String>) {
    (0..RECOVERY_CODE_COUNT)
        .map(|_| {
            let raw = str::random(10).to_lowercase();
            let code = format!("{}-{}", &raw[..5], &raw[5..]);
            let hashed = hash_recovery_code(&code);
            (code, hashed)
        })
        .unzip()
}

/// Recovery codes are random and single-use, so a plain SHA-256 is enough; they're compared
/// ignoring case, spaces and the dash.
fn hash_recovery_code(code: &str) -> String {
    let normalized: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();

    Sha256::digest(normalized.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Turns two-factor on with the app being set up, from the step its first code matched, and
/// returns the recovery codes to show once.
pub async fn confirm(user: &mut User, step: i64) -> laravel::Result<Vec<String>> {
    let (codes, hashed) = new_recovery_codes();
    user.update()
        .two_factor_confirmed_at(Some(laravel::now()))
        .two_factor_last_step(Some(step))
        .two_factor_recovery_codes(Some(hashed))
        .await?;

    Ok(codes)
}

/// Turns two-factor off and forgets the app and the recovery codes.
pub async fn turn_off(user: &mut User) -> laravel::Result<()> {
    user.update()
        .two_factor_secret(None::<String>)
        .two_factor_confirmed_at(None::<Timestamp>)
        .two_factor_recovery_codes(None::<Vec<String>>)
        .two_factor_last_step(None::<i64>)
        .await?;

    Ok(())
}

/// Tells a person their two-factor sign-in changed, or that someone is guessing their codes, so
/// what they didn't do themselves doesn't go unnoticed.
#[derive(Mailable)]
#[mail(subject = "{headline}")]
pub struct TwoFactorNoticeEmail {
    pub name: String,
    pub headline: String,
    pub message: String,
}

/// What happened to someone's two-factor sign-in.
pub enum Change {
    TurnedOn,
    TurnedOff,
    /// Reset by someone else, named, with their account when a person did it.
    Reset {
        by: String,
        by_user_id: Option<uuid::Uuid>,
    },
    RecoveryCodeUsed {
        left: usize,
    },
    NewRecoveryCodes,
    /// Someone with the right password keeps entering wrong codes.
    WrongCodes,
}

/// Records a change to `user`'s two-factor sign-in in their log, and emails them about it.
pub async fn tell(user: &User, change: Change) -> laravel::Result<()> {
    let (action, actor_id, metadata) = match &change {
        Change::TurnedOn => ("two_factor.enabled", Some(user.id), None),
        Change::TurnedOff => ("two_factor.disabled", Some(user.id), None),
        Change::Reset { by, by_user_id } => (
            "two_factor.reset",
            *by_user_id,
            Some(serde_json::json!({ "by": by.trim_end_matches(',') })),
        ),
        Change::RecoveryCodeUsed { .. } => ("two_factor.recovery_code_used", Some(user.id), None),
        Change::NewRecoveryCodes => ("two_factor.recovery_codes_replaced", Some(user.id), None),
        // Whoever it is hasn't shown they're the person.
        Change::WrongCodes => ("two_factor.wrong_codes", None, None),
    };
    UserLog::record(user.id, None, actor_id, action, metadata).await?;

    let (headline, message) = match change {
        Change::TurnedOn => (
            "Two-factor sign-in is on".to_string(),
            "Signing in to Paperless now asks for a code from your authenticator app as well as your password."
                .to_string(),
        ),
        Change::TurnedOff => (
            "Two-factor sign-in is off".to_string(),
            "Signing in to Paperless no longer asks for a code from your authenticator app.".to_string(),
        ),
        Change::Reset { by, .. } => (
            "Your two-factor sign-in was reset".to_string(),
            format!(
                "{by} reset your two-factor sign-in, and you were signed out. Next time you sign in, you'll be asked to set it up again if your organization requires it."
            ),
        ),
        Change::RecoveryCodeUsed { left } => (
            "A recovery code was used".to_string(),
            format!(
                "Someone signed in to your account with one of your recovery codes. You have {left} left; you can make new ones under Settings → Security."
            ),
        ),
        Change::NewRecoveryCodes => (
            "You have new recovery codes".to_string(),
            "New recovery codes were made for your account, and the old ones no longer work.".to_string(),
        ),
        Change::WrongCodes => (
            "Someone is entering wrong sign-in codes".to_string(),
            "Someone entered your password correctly, then several wrong two-factor codes. They weren't signed in. If it was you, wait a few minutes and try again."
                .to_string(),
        ),
    };

    mail::to(user)
        .queue(TwoFactorNoticeEmail {
            name: user.name.clone(),
            headline,
            message,
        })
        .await
}

/// Turns off someone else's two-factor sign-in, for when they lost their app and their recovery
/// codes: signs them out everywhere, so whoever might hold their device is out too, and tells
/// them. `by` names who did it, as the person will read it.
pub async fn reset(user: &mut User, by: &str, by_user_id: Option<uuid::Uuid>) -> laravel::Result<()> {
    turn_off(user).await?;
    user.update().remember_token(None::<RememberToken>).await?;
    db::table("sessions")
        .filter(col("user_id").eq(user.id))
        .delete()
        .await?;

    tracing::info!(user_id = %user.id, by, "Two-factor sign-in reset");
    tell(
        user,
        Change::Reset {
            by: by.to_string(),
            by_user_id,
        },
    )
    .await
}

/// Remembers, between the password and the code, who is signing in.
pub fn start_challenge(session: &Session, user: &User, remember: bool) {
    session.put(PENDING_USER, user.id);
    session.put(PENDING_SINCE, laravel::now().timestamp().as_second());
    session.put(PENDING_REMEMBER, remember);
}

/// Who is between the password and the code, and whether to remember them, unless it's been too
/// long since the password.
pub async fn pending(session: &Session) -> laravel::Result<Option<(User, bool)>> {
    let (Some(user_id), Some(since)) = (
        session.get::<uuid::Uuid>(PENDING_USER),
        session.get::<i64>(PENDING_SINCE),
    ) else {
        return Ok(None);
    };
    if laravel::now().timestamp().as_second() - since > PENDING_FOR_SECONDS {
        end_challenge(session);
        return Ok(None);
    }

    let remember = session.get::<bool>(PENDING_REMEMBER).unwrap_or(false);
    Ok(User::find(user_id).await?.map(|user| (user, remember)))
}

pub fn end_challenge(session: &Session) {
    session.forget(PENDING_USER);
    session.forget(PENDING_SINCE);
    session.forget(PENDING_REMEMBER);
}

/// How `user` confirms it's them before deciding: a code if they use an authenticator app, or
/// else their password.
pub fn confirms_with(user: &User) -> IdentityConfirmation {
    if user.has_two_factor() {
        IdentityConfirmation::TwoFactor
    } else {
        IdentityConfirmation::Password
    }
}

/// How `user` confirmed it was them in this session, if it was recent enough to cover another
/// decision.
pub fn recently_confirmed(session: &Session, user: &User) -> Option<IdentityConfirmation> {
    let user_id = session.get::<uuid::Uuid>(CONFIRMED_USER)?;
    let since = session.get::<i64>(CONFIRMED_SINCE)?;
    let with = session.get::<IdentityConfirmation>(CONFIRMED_WITH)?;

    (user_id == user.id && laravel::now().timestamp().as_second() - since <= CONFIRMED_FOR_SECONDS).then_some(with)
}

/// Checks `answer`, a code or a password as [`confirms_with`] says, and on success remembers it in
/// the session for the next few minutes. `None` when it's wrong.
pub async fn confirm_identity(
    session: &Session,
    user: &mut User,
    answer: &str,
) -> laravel::Result<Option<IdentityConfirmation>> {
    let with = confirms_with(user);
    let right = match with {
        IdentityConfirmation::TwoFactor => use_code(user, answer).await?,
        IdentityConfirmation::Password => laravel::hash::check(answer, &user.password).await,
    };
    if !right {
        return Ok(None);
    }

    session.put(CONFIRMED_USER, user.id);
    session.put(CONFIRMED_SINCE, laravel::now().timestamp().as_second());
    session.put(CONFIRMED_WITH, with);
    Ok(Some(with))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_codes_are_compared_loosely_and_stored_hashed() {
        let (codes, hashed) = new_recovery_codes();
        assert_eq!(codes.len(), RECOVERY_CODE_COUNT);
        assert!(codes.iter().all(|code| code.len() == 11 && code.as_bytes()[5] == b'-'));
        assert!(!hashed.contains(&codes[0]));

        assert_eq!(hash_recovery_code(&codes[0]), hashed[0]);
        assert_eq!(
            hash_recovery_code(&codes[0].to_uppercase().replace('-', " ")),
            hashed[0]
        );
    }
}
