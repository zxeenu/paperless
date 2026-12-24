use laravel::db;
use laravel::hash::PasswordHash;
use laravel::inertia::Inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use route_macros::post;
use serde_json::json;

use super::{create_page, pending, verification_page};
use crate::http::cross_domain::url_on;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::legal::{LegalDocumentKind, LegalLibrary};
use crate::models::dynamic_tenant_config::LanguageMode;
use crate::models::{
    AcceptedFrom, ConfigKey, DynamicTenantConfig, Language, LegalAcceptance, PermissionName, Role, Tenant, TenantAlias,
    TenantPermission, TenantUser, User, UserAlias, UserRole,
};
use crate::registration::{SESSION_KEY, SignInHandoff, domain_for, issue_handoff, subdomain_for, subdomain_problem};
use crate::text;

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct StoreRegistrationOrganization {
    #[validate(required, max_length(255))]
    pub name: String,
    /// Whether the organization also works in Dhivehi, as the page offers while it's turned on.
    pub dhivehi: Option<bool>,
    /// With Dhivehi: the organization's name in it.
    #[validate(max_length(255))]
    pub organization_name_dv: Option<String>,
    /// With Dhivehi: the new account's name in it.
    #[validate(max_length(255))]
    pub your_name_dv: Option<String>,
    /// With Dhivehi: signed copies get a Dhivehi audit trail besides the English one.
    pub audit_trail_in_dhivehi: Option<bool>,
    /// With Dhivehi: notifications are written in it rather than English.
    pub notifications_in_dhivehi: Option<bool>,
    /// They agree, for themselves and the organization, to the versions the page listed: needed
    /// once any is published.
    pub accept_legal: Option<bool>,
}

/// What an organization working in Dhivehi starts with, chosen when it's registered.
struct Dhivehi {
    organization_name: String,
    your_name: String,
    audit_trail: bool,
    notifications: bool,
}

impl StoreRegistrationOrganization {
    /// The Dhivehi set-up asked for, checked: both names given, and Dhivehi still turned on.
    async fn dhivehi(&self) -> laravel::Result<Option<Dhivehi>> {
        if self.dhivehi != Some(true) {
            return Ok(None);
        }
        if !Language::enabled_codes().await?.iter().any(|code| code == DHIVEHI) {
            invalid!("dhivehi" => crate::tr!("registration.dhivehiIsntAvailable"));
        }

        let organization_name = text::clean_line(self.organization_name_dv.as_deref().unwrap_or_default());
        let your_name = text::clean_line(self.your_name_dv.as_deref().unwrap_or_default());
        let mut errors = InvalidInput::new();
        if organization_name.is_empty() {
            errors.add(
                "organization_name_dv",
                crate::tr!("registration.enterTheOrganizationsName"),
            );
        }
        if your_name.is_empty() {
            errors.add("your_name_dv", crate::tr!("registration.enterYourNameInDhivehi"));
        }
        if !errors.is_empty() {
            return Err(errors.into());
        }

        Ok(Some(Dhivehi {
            organization_name,
            your_name,
            audit_trail: self.audit_trail_in_dhivehi.unwrap_or(false),
            notifications: self.notifications_in_dhivehi.unwrap_or(false),
        }))
    }
}

/// The language code organizations can opt into while registering.
pub const DHIVEHI: &str = "dv";
/// Where an organization working in Dhivehi keeps time.
const MALDIVES: &str = "Indian/Maldives";

/// Creates the account and its organization together, with every permission and the new account
/// as its admin, then signs in on the organization's own subdomain. An organization that works in
/// Dhivehi also starts with it among its languages, its own and the account's names in it, the
/// Maldives' timezone, and the audit trail and notification languages it chose.
#[post(
    path = "/register/organization",
    group = Web,
    body = StoreRegistrationOrganization,
    responses(StatusCode::FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(
    session: Session,
    inertia: Inertia,
    library: Inject<LegalLibrary>,
    form: ValidRequest<StoreRegistrationOrganization>,
) -> laravel::Result<Response> {
    let pending = match pending(&session) {
        Ok(pending) => pending,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    if !pending.verified {
        return Ok(redirect!(verification_page::handler).into_response());
    }

    let name = form.name.trim().to_string();
    let subdomain = subdomain_for(&name);
    let dhivehi = form.dhivehi().await?;
    let agreements = library.in_force_among(&LegalDocumentKind::ALL);
    if !agreements.is_empty() && form.accept_legal != Some(true) {
        invalid!("accept_legal" => crate::tr!("legal.agreeToTheTerms"));
    }
    let agreed_from = AcceptedFrom::request(form.request(), None);

    if let Some(problem) = subdomain_problem(&subdomain).await? {
        invalid!("name" => problem);
    }

    // The address was free when the sign-up started, but someone may have taken it since.
    if User::query().filter(User::email.eq(&pending.email)).exists().await? {
        session.forget(SESSION_KEY);
        return Ok(redirect!(create_page::handler).into_response());
    }

    let (user, tenant) = db::transaction(async |_| {
        let user = create!(User {
            name: pending.name.clone(),
            email: pending.email.clone(),
            email_verified_at: laravel::now().timestamp(),
            role: UserRole::Customer,
            password: PasswordHash::from(pending.password_hash.as_str()),
        })
        .await?;

        let tenant = create!(Tenant {
            name: name.clone(),
            slug: subdomain.clone(),
            domain: domain_for(&subdomain),
            timezone: if dhivehi.is_some() { MALDIVES } else { "UTC" },
        })
        .await?;
        if let Some(dhivehi) = &dhivehi {
            set_up_dhivehi(&tenant, &user, dhivehi).await?;
        }

        TenantPermission::sync(tenant.id, &PermissionName::ALL, Some(user.id)).await?;
        let admin_role = Role::ensure_admin(tenant.id).await?;

        create!(TenantUser {
            tenant_id: tenant.id,
            user_id: user.id,
            role: "customer",
        })
        .await?;
        admin_role.ensure_assigned(user.id).await?;
        let from = AcceptedFrom {
            tenant_id: Some(tenant.id),
            ..agreed_from
        };
        LegalAcceptance::record(&user, &agreements, &from).await?;

        Ok((user, tenant))
    })
    .await?;

    session.forget(SESSION_KEY);

    tracing::info!(user_id = %user.id, tenant_id = %tenant.id, domain = %tenant.domain, "Organization registered");

    let token = issue_handoff(&SignInHandoff {
        user_id: user.id,
        tenant_id: tenant.id,
    })
    .await?;

    Ok(inertia
        .location(url_on(
            &form.request().url(),
            &tenant.domain,
            &super::handoff_page::path(&token),
        ))
        .into_response())
}

async fn set_up_dhivehi(tenant: &Tenant, user: &User, dhivehi: &Dhivehi) -> laravel::Result<()> {
    DynamicTenantConfig::set(tenant.id, ConfigKey::ExtraLanguages, json!([DHIVEHI]), user.id).await?;
    let audit_trail_mode = mode_if(dhivehi.audit_trail, LanguageMode::Both);
    DynamicTenantConfig::set(tenant.id, ConfigKey::AuditTrailMode, audit_trail_mode, user.id).await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::AuditTrailLanguage, json!(DHIVEHI), user.id).await?;
    let notification_mode = mode_if(dhivehi.notifications, LanguageMode::Language);
    DynamicTenantConfig::set(tenant.id, ConfigKey::NotificationMode, notification_mode, user.id).await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::NotificationLanguage, json!(DHIVEHI), user.id).await?;
    TenantAlias::set(tenant.id, DHIVEHI, Some(&dhivehi.organization_name)).await?;
    UserAlias::set(user.id, DHIVEHI, Some(&dhivehi.your_name)).await
}

fn mode_if(chosen: bool, mode: LanguageMode) -> serde_json::Value {
    json!(if chosen { mode } else { LanguageMode::English }.name())
}
