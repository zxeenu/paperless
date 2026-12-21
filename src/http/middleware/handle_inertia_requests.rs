use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::domains::Domains;
use crate::config::mailpit::Mailpit;
use crate::config::reverb_client::ReverbClient;
use crate::config::rustfs::RustFs;
use crate::http::cross_domain::url_on;
use crate::http::handlers::platform;
use crate::impersonation::IMPERSONATOR_SESSION_KEY;
use crate::models::{
    ConfigKey, DynamicPlatformConfig, DynamicTenantConfig, NotificationDelivery, PermissionName, PlatformConfigKey,
    Tenant, TenantAlias, TenantUser, User, UserAlias,
};
use crate::tenancy::is_platform_only;

pub struct HandleInertiaRequests;

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct SharedPageProps {
    pub name: String,
    pub status: Option<String>,
    pub environment: String,
    /// The app's version, from `Cargo.toml` when it was built, shown in the signed-in header.
    pub app_version: String,
    /// The platform's banner (`banner`), shown across the top of every page; `None` for none.
    pub banner: Option<String>,
    /// The signed-in user, whose `users.{id}` channel carries their notifications.
    pub user_id: Option<laravel::db::sqlx::types::uuid::Uuid>,
    pub user_name: Option<String>,
    /// The organization being viewed, whose `tenants.{id}.documents` channel carries document changes.
    pub tenant_id: Option<laravel::db::sqlx::types::uuid::Uuid>,
    /// The organization's name and logo, for the header; set with `tenant_id`.
    pub organization_name: Option<String>,
    pub organization_logo_url: Option<String>,
    /// The organization's timezone, which date boxes may print in; set with `tenant_id`.
    pub organization_timezone: Option<String>,
    /// The IANA timezone the signed-in person reads times in: their own choice, else the
    /// organization's, else UTC.
    pub timezone: Option<String>,
    /// The real user's name, while they act as `user_id`.
    pub impersonator_name: Option<String>,
    /// Whether to offer the Users page; mirrors `UserPolicy::view_any`.
    pub can_view_users: bool,
    /// Whether to offer the Roles page; mirrors `RolePolicy::manage`.
    pub can_manage_roles: bool,
    /// Whether to offer the Groups page; mirrors `GroupPolicy::manage`.
    pub can_manage_groups: bool,
    /// Whether to offer the Organization page; mirrors `TenantPolicy::manage`.
    pub can_manage_organization: bool,
    /// Whether to offer the organization's Documents page; mirrors `DocumentPolicy::view_any`.
    pub can_view_all_documents: bool,
    /// Whether to offer the organization's Workflows page; mirrors `DocumentWorkflowPolicy::view_any`.
    pub can_view_all_workflows: bool,
    /// Whether to offer the organization's Folders page; mirrors `FolderPolicy::reassign`.
    pub can_reassign_folders: bool,
    /// Whether to offer the organization's impersonation logs; mirrors `ImpersonationLogPolicy::view_any`.
    pub can_view_impersonation_logs: bool,
    /// Whether to offer the organization's Notifications page; mirrors `NotificationSettingPolicy::manage`.
    pub can_manage_notifications: bool,
    /// How many inbox notifications in this organization the user hasn't read, for the bell.
    pub unread_notifications: u64,
    /// Whether the sidebar offers the Folders page; the organization's `navigation.show_folders`.
    pub show_folders: bool,
    /// Whether this host serves only the platform admin pages, so the tenant pages are left out.
    pub on_platform: bool,
    /// Where platform admins manage every tenant's users; `None` for everyone else.
    pub platform_url: Option<String>,
    /// Development tools running beside the app, linked for platform admins. Only in the local
    /// environment; empty everywhere else.
    pub local_tools: Vec<LocalTool>,
    /// Where the browser connects to Reverb for live updates.
    pub reverb_key: String,
    pub reverb_host: String,
    pub reverb_port: u16,
    pub reverb_scheme: String,
}

/// A development tool's name and web address, such as Mailpit's.
// Inline: the shared props' schema is exported without the types it refers to.
#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
#[schemars(inline)]
pub struct LocalTool {
    pub label: String,
    pub url: String,
}

/// The tools to link for `user`: Mailpit while it's the mailer, and the storage console. The
/// browser shows each only once it answers, so a stopped one isn't linked.
fn local_tools(user: Option<&User>) -> Vec<LocalTool> {
    let config = laravel::config();
    if !config.app.env.is_local() || !user.is_some_and(User::is_platform_admin) {
        return Vec::new();
    }

    let mut tools = Vec::new();
    if config.mail.default == "mailpit" {
        tools.push(LocalTool {
            label: "Mailpit".to_string(),
            url: config.section::<Mailpit>().url.clone(),
        });
    }
    tools.push(LocalTool {
        label: "Storage console".to_string(),
        url: config.section::<RustFs>().console_url.clone(),
    });

    tools
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let environment = &laravel::config().app.env.to_string();
        let user: Option<User> = request.user().await?;
        let language = super::localize::language_of(request).await;

        // Shared props are built before route middleware such as `identify_tenant` runs, so the
        // tenant is looked up from the host here rather than read from the request context.
        let tenant = match &user {
            Some(user) => member_tenant(&request.host(), user).await?,
            None => None,
        };
        let tenant_id = tenant.as_ref().map(|tenant| tenant.id);
        let show_folders = match tenant_id {
            Some(tenant_id) => DynamicTenantConfig::flag(tenant_id, ConfigKey::ShowFolders).await?,
            None => true,
        };

        // The policy reads the tenant from the request context, which isn't set yet.
        let held = match (&user, tenant_id) {
            (Some(user), Some(tenant_id)) => user.held_permissions(tenant_id).await?,
            _ => Vec::new(),
        };

        let unread_notifications = match (&user, tenant_id) {
            (Some(user), Some(tenant_id)) => NotificationDelivery::unread_count(tenant_id, user.id).await?,
            _ => 0,
        };

        let impersonator_id = request
            .session()
            .ok()
            .and_then(|session| session.get::<laravel::db::sqlx::types::uuid::Uuid>(IMPERSONATOR_SESSION_KEY));
        let impersonator_name = match impersonator_id {
            Some(id) => User::find(id).await?.map(|user| user.name),
            None => None,
        };

        let platform_domain = &laravel::config().section::<Domains>().platform.clone();
        let on_platform = is_platform_only(&request.host()).await?;
        let platform_url = user
            .as_ref()
            .filter(|user| user.is_platform_admin())
            .map(|_| url_on(&request.url(), platform_domain, &platform::users::index_page::path()));

        let reverb = laravel::config().section::<ReverbClient>().clone();

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            environment => environment,
            app_version => env!("CARGO_PKG_VERSION"),
            banner => DynamicPlatformConfig::text(PlatformConfigKey::Banner).await?,
            user_id => user.as_ref().map(|user| user.id),
            user_name => match &user {
                Some(user) => Some(named(language, &user.name, UserAlias::of(user.id)).await?),
                None => None,
            },
            tenant_id => tenant_id,
            organization_name => match &tenant {
                Some(tenant) => Some(named(language, &tenant.name, TenantAlias::of(tenant.id)).await?),
                None => None,
            },
            organization_logo_url => tenant.as_ref().and_then(Tenant::logo_url),
            organization_timezone => tenant.as_ref().map(|tenant| tenant.timezone.clone()),
            timezone => user.as_ref().map(|user| user.reads_times_in(tenant.as_ref())),
            impersonator_name => impersonator_name,
            can_view_users => held.contains(&PermissionName::ViewUsers),
            can_manage_roles => held.contains(&PermissionName::ManageRoles),
            can_manage_groups => held.contains(&PermissionName::ManageGroups),
            can_manage_organization => held.contains(&PermissionName::ManageOrganization),
            can_view_all_documents => held.contains(&PermissionName::ViewAnyDocument),
            can_view_all_workflows => held.contains(&PermissionName::ViewAnyWorkflow),
            can_reassign_folders => held.contains(&PermissionName::ReassignFolders),
            can_view_impersonation_logs => held.contains(&PermissionName::ViewImpersonationLogs),
            can_manage_notifications => held.contains(&PermissionName::ManageNotifications),
            unread_notifications => unread_notifications,
            show_folders => show_folders,
            on_platform => on_platform,
            platform_url => platform_url,
            local_tools => local_tools(user.as_ref()),
            reverb_key => reverb.key,
            reverb_host => reverb.host,
            reverb_port => reverb.port,
            reverb_scheme => reverb.scheme
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// `name`, or what its owner wrote for it in `language` when the page isn't English.
async fn named(
    language: &str,
    name: &str,
    aliases: impl Future<Output = laravel::Result<std::collections::BTreeMap<String, String>>>,
) -> laravel::Result<String> {
    if language == crate::i18n::ENGLISH {
        return Ok(name.to_string());
    }
    Ok(aliases.await?.remove(language).unwrap_or_else(|| name.to_string()))
}

/// The organization at `host`, but only when the user is one of its members.
async fn member_tenant(host: &str, user: &User) -> laravel::Result<Option<Tenant>> {
    let Some(tenant) = Tenant::for_host(host).await? else {
        return Ok(None);
    };

    let member = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(user.id))
        .exists()
        .await?;

    Ok(member.then_some(tenant))
}
