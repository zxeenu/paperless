use laravel::db;
use laravel::hash::PasswordHash;
use laravel::inertia::Inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use super::{create_page, pending, verification_page};
use crate::http::cross_domain::url_on;
use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::{PermissionName, Role, Tenant, TenantPermission, TenantUser, User, UserRole};
use crate::registration::{SESSION_KEY, SignInHandoff, domain_for, issue_handoff, subdomain_for, subdomain_problem};

#[laravel::input]
#[validate(anyone)]
#[derive(schemars::JsonSchema)]
pub struct StoreRegistrationOrganization {
    #[validate(required, max_length(255))]
    pub name: String,
}

/// Creates the account and its organization together, with every permission and the new account
/// as its admin, then signs in on the organization's own subdomain.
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

    if let Some(problem) = subdomain_problem(&subdomain).await? {
        let mut errors = InvalidInput::new();
        errors.add("name", problem);
        return Err(errors.into());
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
            timezone: "UTC",
        })
        .await?;

        TenantPermission::sync(tenant.id, &PermissionName::ALL, Some(user.id)).await?;
        let admin_role = Role::ensure_admin(tenant.id).await?;

        create!(TenantUser {
            tenant_id: tenant.id,
            user_id: user.id,
            role: "member",
        })
        .await?;
        admin_role.ensure_assigned(user.id).await?;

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
            &format!("/register/handoff/{token}"),
        ))
        .into_response())
}
