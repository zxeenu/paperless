use crate::http::middleware::{HandleInertiaRequests, SharedPageProps, example_middleware};
use crate::models::User;
use crate::routes;
use laravel::foundation::ApplicationBuilder;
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
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
