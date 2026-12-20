use laravel::auth::Auth;
use laravel::db;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use super::open_invitation;
use crate::events::workflows::WorkflowChanged;
use crate::http::handlers::public::login_action::{account_key, account_limit};
use crate::http::handlers::public::login_page;
use crate::http::handlers::settings_aliases::{AliasInput, names};
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{Language, User, UserAlias};
use crate::tenancy::CurrentTenant;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct AcceptInvitation {
    /// Their name; needed unless the email already has an account.
    #[validate(max_length(255))]
    pub name: Option<String>,
    /// Their password; needed unless the email already has an account.
    #[validate(password, confirmed)]
    #[schemars(with = "Option<String>")]
    pub password: Option<Password>,
    /// The password of the account the email already has, proving it's theirs; needed when it has
    /// one, instead of everything else.
    #[schemars(with = "Option<String>")]
    pub current_password: Option<Password>,
    /// Their name in each language the organization uses besides English, as the page lists
    /// them; needed for each unless the email already has an account.
    #[validate(max_items(20))]
    pub aliases: Option<Vec<AliasInput>>,
}

/// Accepts an invitation: makes the person's account with the name and password they chose, and
/// their name in each of the organization's other languages, and their membership, then sends
/// them to sign in. An email that already has an account only joins, with that account's password,
/// and keeps its names: the link alone doesn't prove it's them.
#[post(
    path = "/invitations/{token}",
    group = Web,
    body = AcceptInvitation,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY, StatusCode::TOO_MANY_REQUESTS),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(
    auth: Auth<User>,
    tenant: Option<CurrentTenant>,
    Params(token): Params<String>,
    form: ValidRequest<AcceptInvitation>,
) -> laravel::Result<Redirect> {
    rate_limit::attempt(&format!("invitation:{}", form.request().ip()), Limit::per_minute(10)).await??;

    let refused = || {
        let mut errors = InvalidInput::new();
        errors.add("invitation", crate::tr!("users.thisInvitationCantBe"));
        Err(errors.into())
    };
    let Some(invitation) = open_invitation(&token, tenant).await? else {
        return refused();
    };

    let has_account = User::query().filter(User::email.eq(&invitation.email)).exists().await?;
    if has_account {
        confirm_account(&auth, &invitation.email, form.current_password.as_ref()).await?;
    }
    let name = form.name.as_deref().map(str::trim).unwrap_or_default();
    let languages = if has_account {
        Vec::new()
    } else {
        Language::of_organization(invitation.tenant_id).await?
    };
    let aliases = names(form.aliases.as_deref().unwrap_or_default(), &languages)?;
    let unnamed: Vec<&Language> = languages
        .iter()
        .filter(|language| {
            !aliases
                .iter()
                .any(|(named, name)| named.code == language.code && name.is_some())
        })
        .collect();
    if !has_account && (name.is_empty() || form.password.is_none() || !unnamed.is_empty()) {
        let mut errors = InvalidInput::new();
        if name.is_empty() {
            errors.add("name", crate::tr!("users.enterYourName2"));
        }
        if form.password.is_none() {
            errors.add("password", crate::tr!("users.chooseAPassword2"));
        }
        for language in unnamed {
            errors.add(
                format!("aliases.{}", language.code),
                crate::tr!("users.enterYourNameIn", language = language.name),
            );
        }
        return Err(errors.into());
    }

    let new_account = form
        .password
        .as_ref()
        .filter(|_| !has_account)
        .map(|password| (name, password));
    // Boxed, as together these are too large for a thread's stack.
    let accepted = db::transaction(async |_| {
        let Some(user) = Box::pin(invitation.accept(new_account)).await? else {
            return Ok(None);
        };
        for (language, name) in &aliases {
            UserAlias::set(user.id, &language.code, name.as_deref()).await?;
        }
        Ok(Some(user))
    })
    .await?;
    let Some(user) = accepted else {
        return refused();
    };
    WorkflowChanged::announce_for_signatory(invitation.tenant_id, user.id).await;

    let status = if has_account {
        crate::tr!("users.youveJoined")
    } else {
        crate::tr!("users.yourAccountIsReady")
    };

    Ok(redirect!(login_page::handler).with("status", status))
}

/// Refuses (`422`) unless `password` is that of the account `email` has. Counted with sign-in's
/// tries for the account, so this is no way around its limit.
async fn confirm_account(auth: &Auth<User>, email: &str, password: Option<&Password>) -> laravel::Result<()> {
    let refused = |problem: String| {
        let mut errors = InvalidInput::new();
        errors.add("current_password", problem);
        Err(errors.into())
    };
    let Some(password) = password else {
        return refused(crate::tr!("users.enterYourPassword"));
    };

    let key = account_key(email);
    rate_limit::attempt(&key, account_limit()).await??;
    if auth.validate(email, password).await?.is_none() {
        return refused(crate::tr!("users.thatPasswordIsntRight"));
    }

    rate_limit::clear(&key).await
}
