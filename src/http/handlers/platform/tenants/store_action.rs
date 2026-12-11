use laravel::auth::{Authenticated, Passwords};
use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::ensure_domain_is_a_host;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::password_resets::send_reset_link;
use crate::messages::Message;
use crate::models::{PermissionName, Role, Tenant, TenantPermission, TenantUser, User, UserRole};
use laravel::validation::InvalidInput;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreTenantRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, alpha_dash, max_length(100), unique(Tenant::slug))]
    pub slug: String,
    /// The host its members sign in on, such as `acme.example.com`.
    #[transform(lowercase)]
    #[validate(required, max_length(255), unique(Tenant::domain))]
    pub domain: String,
    /// The permissions it may use from the start.
    #[serde(default)]
    #[validate(distinct)]
    pub permissions: Vec<PermissionName>,
    /// The organization's first admin, if known yet. Someone who already has an account just
    /// joins; a new account also needs `admin_name`.
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    pub admin_email: Option<String>,
    #[validate(max_length(255))]
    pub admin_name: Option<String>,
}

/// Creates an organization with the permissions it may use, its protected Admin role, and, when
/// given, its first admin holding that role. A new admin account gets an email to choose its
/// password.
#[post(
    path = "/platform/tenants",
    group = Platform,
    body = StoreTenantRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    passwords: Passwords<User>,
    request: ValidRequest<StoreTenantRequest>,
) -> laravel::Result<HttpResponse> {
    let domain = request.domain.trim().to_string();
    ensure_domain_is_a_host(&domain)?;
    let email = request
        .admin_email
        .as_deref()
        .map(str::trim)
        .filter(|email| !email.is_empty());
    let name = request
        .admin_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let existing = match email {
        Some(email) => User::query().filter(User::email.eq(email)).first().await?,
        None => None,
    };

    if email.is_some() && existing.is_none() && name.is_none() {
        let mut errors = InvalidInput::new();
        errors.add(
            "admin_name",
            "Give the new admin's name, so their account can be created.",
        );
        return Err(errors.into());
    }

    let (tenant, first_admin) = db::transaction(async |_| {
        let tenant = create!(Tenant {
            name: request.name.trim().to_string(),
            slug: request.slug.trim().to_string(),
            domain: domain.clone(),
            timezone: "UTC",
        })
        .await?;

        TenantPermission::sync(tenant.id, &request.permissions, Some(admin.id)).await?;
        let admin_role = Role::ensure_admin(tenant.id).await?;

        let Some(email) = email else {
            return Ok((tenant, None));
        };
        let first_admin = match existing.clone() {
            Some(user) => user,
            None => {
                create!(User {
                    name: name.unwrap_or_default().to_string(),
                    email: email.to_string(),
                    role: UserRole::Customer,
                    // Nobody knows it: they choose their own through the emailed link.
                    password: laravel::str::random(64),
                })
                .await?
            }
        };

        create!(TenantUser {
            tenant_id: tenant.id,
            user_id: first_admin.id,
            role: "member",
        })
        .await?;
        admin_role.ensure_assigned(first_admin.id).await?;

        Ok((tenant, Some(first_admin)))
    })
    .await?;

    let message = match (first_admin, existing.is_some()) {
        (None, _) => format!("{} was created. It has no admin yet.", tenant.name),
        (Some(first_admin), true) => format!(
            "{} was created. {} already had an account, and is now its admin.",
            tenant.name, first_admin.name
        ),
        (Some(first_admin), false) => {
            send_reset_link(&passwords, &first_admin, &request.request().url(), &tenant.domain).await?;
            format!(
                "{} was created. {} is its admin, and a link to choose a password is on its way.",
                tenant.name, first_admin.name
            )
        }
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
