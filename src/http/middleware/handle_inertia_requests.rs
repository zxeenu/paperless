use std::sync::Arc;

use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;
use tokio::sync::OnceCell;

use crate::config::domains::Domains;
use crate::config::mailpit::Mailpit;
use crate::config::reverb_client::ReverbClient;
use crate::config::rustfs::RustFs;
use crate::http::cross_domain::url_on;
use crate::http::handlers::platform;
use crate::impersonation;
use crate::legal::{LegalDocumentKind, LegalLibrary};
use crate::models::{DynamicPlatformConfig, PlatformConfigKey, Tenant, TenantAlias, TenantUser, User, UserAlias};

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
    /// The terms of service and privacy policy, those with a version in force, for the links at
    /// the foot of pages.
    /// As in their links: `terms`, `privacy`.
    pub legal_documents: Vec<&'static str>,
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
    // Everything that reads the database is lazy: redirects and JSON answers never render the
    // shared props, so they shouldn't pay for them, and a page sees what its handler changed.
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let environment = &laravel::config().app.env.to_string();
        let user: Option<User> = request.user().await?;
        let context = Arc::new(Context {
            user: user.clone(),
            host: request.host(),
            language: super::localize::language_of(request).await,
            impersonator_id: impersonation::impersonator_id(request),
            loaded: OnceCell::new(),
        });

        let platform_domain = &laravel::config().section::<Domains>().platform.clone();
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
            banner => inertia::lazy(async || DynamicPlatformConfig::text(PlatformConfigKey::Banner).await),
            legal_documents => laravel::resolve::<LegalLibrary>()
                .await?
                .in_force_among(&LegalDocumentKind::FOR_MEMBERS)
                .iter()
                .map(|document| document.kind.slug())
                .collect::<Vec<_>>(),
            user_id => user.as_ref().map(|user| user.id),
            user_name => from(&context, |loaded| loaded.user_name.clone()),
            tenant_id => from(&context, |loaded| loaded.tenant.as_ref().map(|tenant| tenant.id)),
            organization_name => from(&context, |loaded| loaded.organization_name.clone()),
            organization_logo_url => from(&context, |loaded| loaded.tenant.as_ref().and_then(Tenant::logo_url)),
            organization_timezone => from(&context, |loaded| loaded.tenant.as_ref().map(|tenant| tenant.timezone.clone())),
            timezone => from(&context, |loaded| loaded.timezone.clone()),
            impersonator_name => from(&context, |loaded| loaded.impersonator_name.clone()),
            on_platform => from(&context, |loaded| loaded.on_platform),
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

/// What the shared props are read from: taken from the request up front, and loaded from the
/// database once, by whichever prop the page asks for first.
struct Context {
    user: Option<User>,
    host: String,
    language: &'static str,
    impersonator_id: Option<laravel::db::sqlx::types::uuid::Uuid>,
    loaded: OnceCell<Loaded>,
}

struct Loaded {
    tenant: Option<Tenant>,
    on_platform: bool,
    user_name: Option<String>,
    organization_name: Option<String>,
    timezone: Option<String>,
    impersonator_name: Option<String>,
}

impl Context {
    async fn loaded(&self) -> laravel::Result<&Loaded> {
        self.loaded.get_or_try_init(|| self.load()).await
    }

    async fn load(&self) -> laravel::Result<Loaded> {
        let user = self.user.as_ref();
        // Shared props are built before route middleware such as `identify_tenant` runs, so the
        // tenant is looked up from the host here rather than read from the request context.
        let host_tenant = Tenant::for_host(&self.host).await?;
        // The platform domain may also be a tenant's, and then it serves that tenant's pages.
        let on_platform = host_tenant.is_none() && laravel::config().section::<Domains>().is_platform(&self.host);
        let tenant = match (user, host_tenant) {
            (Some(user), Some(tenant)) if TenantUser::is_member(tenant.id, user.id).await? => Some(tenant),
            _ => None,
        };

        let impersonator_name = match self.impersonator_id {
            Some(id) => User::find(id).await?.map(|user| user.name),
            None => None,
        };

        Ok(Loaded {
            on_platform,
            user_name: match user {
                Some(user) => Some(named(self.language, &user.name, UserAlias::of(user.id)).await?),
                None => None,
            },
            organization_name: match &tenant {
                Some(tenant) => Some(named(self.language, &tenant.name, TenantAlias::of(tenant.id)).await?),
                None => None,
            },
            timezone: user.map(|user| user.reads_times_in(tenant.as_ref())),
            impersonator_name,
            tenant,
        })
    }
}

/// A shared prop picked from the loaded context.
fn from<T: Serialize + Send + 'static>(
    context: &Arc<Context>,
    pick: impl FnOnce(&Loaded) -> T + Send + 'static,
) -> inertia::Prop {
    let context = context.clone();
    inertia::lazy(async move || context.loaded().await.map(pick))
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
