use laravel::axum::extract::{FromRequestParts, OptionalFromRequestParts};
use laravel::axum::http::request::Parts;
use laravel::context;
use laravel::db::sqlx::types::uuid;
use laravel::http::{Request, StatusCode};

use crate::config::domains::Domains;
use crate::models::{ConfigKey, DynamicTenantConfig, Tenant, TenantUser, User, UserCreationRequest};

/// The organization whose domain the request came to, for handlers and middleware to take as an argument:
/// `CurrentTenant(tenant): CurrentTenant`, or `Option<CurrentTenant>` where a page also works
/// outside an organization. Otherwise a domain that isn't an organization's is `404`.
#[derive(Clone)]
pub struct CurrentTenant(pub Tenant);

impl CurrentTenant {
    /// The organization `request` came to, for validation hooks (`ValidatesRequest::rules`), which
    /// see the request rather than handler arguments.
    pub fn of(request: &Request) -> laravel::Result<&Tenant> {
        request
            .extension::<Self>()
            .map(|Self(tenant)| tenant)
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for CurrentTenant {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> laravel::Result<Self> {
        parts
            .extensions
            .get::<Self>()
            .cloned()
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
    }
}

impl<S: Send + Sync> OptionalFromRequestParts<S> for CurrentTenant {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> laravel::Result<Option<Self>> {
        Ok(parts.extensions.get::<Self>().cloned())
    }
}

/// The current organization's id where there's no argument to take it from: policies and
/// middleware that starts before `identify_tenant`. Handlers and middleware take [`CurrentTenant`].
pub fn current_tenant_id() -> Option<uuid::Uuid> {
    context::get_hidden("tenant_id")
}

/// Whether `host` serves only the platform admin pages. The platform domain may also be a
/// tenant's domain, as in local development, and then it serves that tenant's pages as usual.
pub async fn is_platform_only(host: &str) -> laravel::Result<bool> {
    if !host.eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform) {
        return Ok(false);
    }

    Ok(!Tenant::query()
        .filter(Tenant::domain.eq(host.to_lowercase()))
        .exists()
        .await?)
}

/// The organizations whose sign-in pages may be emailed to `user`, by name: every one they're a
/// member of, except those that chose to be left out (`login.hide_from_sign_in_emails`).
pub async fn sign_in_organizations(user: &User) -> laravel::Result<Vec<Tenant>> {
    let tenant_ids: Vec<uuid::Uuid> = TenantUser::query()
        .filter(TenantUser::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|membership| membership.tenant_id)
        .collect();

    if tenant_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut organizations = Vec::new();
    for tenant in Tenant::query()
        .filter(Tenant::id.is_in(tenant_ids))
        .order_by(Tenant::name.asc())
        .get()
        .await?
    {
        if !DynamicTenantConfig::flag(tenant.id, ConfigKey::HideFromSignInEmails).await? {
            organizations.push(tenant);
        }
    }

    Ok(organizations)
}

/// Whether `user` may sign in at `host`: members at their organization's domain, and platform
/// admins at the platform domain.
pub async fn may_sign_in_at(user: &User, host: &str) -> laravel::Result<bool> {
    if user.is_platform_admin() && host.eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform) {
        return Ok(true);
    }

    match Tenant::for_host(host).await? {
        Some(tenant) => TenantUser::is_member(tenant.id, user.id).await,
        None => Ok(false),
    }
}

/// Whether `user` may reset their password at `host`: where they may sign in, and where they're
/// invited, since accepting needs their password and they may belong nowhere else.
pub async fn may_reset_password_at(user: &User, host: &str) -> laravel::Result<bool> {
    if may_sign_in_at(user, host).await? {
        return Ok(true);
    }

    match Tenant::for_host(host).await? {
        Some(tenant) => UserCreationRequest::is_open_for(tenant.id, &user.email).await,
        None => Ok(false),
    }
}
