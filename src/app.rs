use crate::config::domains::Domains;
use crate::config::mailpit::Mailpit;
use crate::config::rustfs::RustFs;
use crate::config::trusted_external_domains::TrustedExternalDomains;
use crate::config::trusted_proxies::TrustedProxies;
use crate::http::middleware::alert_server_errors::alert_server_errors;
use crate::http::middleware::clean_text_input::clean_text_input;
use crate::http::middleware::localize::{COOKIE as LANGUAGE_COOKIE, localize};
use crate::http::middleware::remember_origin::remember_origin;
use crate::http::middleware::security_headers::security_headers;
use crate::http::middleware::{HandleInertiaRequests, SharedPageProps, example_middleware};
use crate::models::User;
use crate::notifications::mailpit::MailpitTransport;
use crate::routes;
use laravel::config::mail::MailerConfig;
use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::ConvertEmptyStringsToNull;
use laravel::{Application, inertia, model};
use laravel_openapi::OpenApiServiceProvider;
use laravel_openapi::schemars::JsonSchema;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_providers(|providers| {
            providers.add(crate::routes::register_openapi_operations(
                OpenApiServiceProvider::new()
                    .ignore_default_routes()
                    .routes(|_| true)
                    .with_document_transformers(|document| {
                        let schema =
                            SharedPageProps::json_schema(&mut laravel_openapi::schemars::SchemaGenerator::default());

                        document
                            .schemas
                            .insert("SharedPageProps".to_string(), serde_json::to_value(schema).unwrap());

                        document.servers.clear();
                        document.add_server("/", "");
                    }),
            ));
        })
        .with_views(|views, _| {
            views.minijinja(|environment| {
                environment.add_function("t", crate::i18n::template_message);
                environment.add_function("direction", crate::i18n::template_direction);
            });
        })
        .with_config(|config, _env| {
            config.mail.add_mailer("mailpit", MailerConfig::custom("mailpit"));
        })
        .with_services(|app| {
            app.mail().extend("mailpit", async |app, _mailer| {
                Ok(MailpitTransport {
                    url: app.config().section::<Mailpit>().url.clone(),
                })
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .booted(async |_| {
            let config = laravel::config();
            if let Some(problem) = config.section::<RustFs>().weak_token(&config.app.env) {
                return Err(laravel::Error::msg(format!(
                    "Refusing to start: {problem}. Generate one with `openssl rand -hex 32`."
                )));
            }

            Ok(())
        })
        .with_middleware(|middleware, config| {
            let proxies: Vec<&str> = config
                .section::<TrustedProxies>()
                .proxies
                .iter()
                .map(|proxy| proxy.trim())
                .filter(|proxy| !proxy.is_empty())
                .collect();

            // Without TRUSTED_PROXIES, keep the framework's default, which trusts every proxy on
            // Laravel Cloud and none elsewhere.
            if !proxies.is_empty()
                && let Err(error) = middleware.try_trust_proxies(proxies)
            {
                tracing::warn!("TRUSTED_PROXIES is invalid, so no proxies are trusted: {error}");
            }

            // In production the framework answers only APP_URL's host and its subdomains. The
            // storage webhook arrives on an internal name, such as `app` in Docker, so those
            // names are trusted too.
            let platform = config.section::<Domains>().platform.clone();
            let mut hosts = vec![platform.clone(), format!("*.{platform}")];
            hosts.extend(
                config
                    .section::<TrustedExternalDomains>()
                    .domains
                    .split(',')
                    .map(|domain| domain.trim().to_string())
                    .filter(|domain| !domain.is_empty()),
            );
            middleware.trust_hosts(hosts);

            // A setting's `value` is checked against its type, and an empty text setting, such as
            // no welcome message, is a real value rather than a missing one.
            middleware.replace(ConvertEmptyStringsToNull::except(["value"]));
            // Set by the frontend to the language the page is shown in, so the server answers in
            // it too; it isn't a secret.
            middleware.replace(EncryptCookies::except([LANGUAGE_COOKIE]));

            middleware.web(|web| {
                // Before anything reads the input, so validation and handlers see it clean.
                web.prepend(clean_text_input)
                    .prepend(alert_server_errors)
                    .append(remember_origin)
                    .append(security_headers)
                    .append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware)
                    // Innermost, so it sees the errors a handler's refusal flashed or answered with.
                    .append(localize);
            });
            middleware.api(|api| {
                api.prepend(alert_server_errors);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
