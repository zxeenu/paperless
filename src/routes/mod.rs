pub mod api;
pub mod channels;
pub mod web;

use laravel::{http::IntoMiddleware, routing::Router};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RouteGroup {
    Web,
    Platform,
    Api,
}

pub struct RouteRegistration {
    pub group: RouteGroup,
    pub path: &'static str,
    pub register: fn(&mut Router),
    pub openapi: fn(laravel_openapi::OpenApiServiceProvider) -> laravel_openapi::OpenApiServiceProvider,
}

inventory::collect!(RouteRegistration);

pub fn register_tagged_routes<M>(router: &mut Router, group: RouteGroup, middleware: Option<M>)
where
    M: IntoMiddleware,
{
    let register = |router: &mut Router| {
        for registration in inventory::iter::<RouteRegistration> {
            if registration.group == group {
                (registration.register)(router);
            }
        }
    };

    match middleware {
        Some(middleware) => router.middleware(middleware).group(register),
        None => router.group(register),
    }
}

const COMMON_ERROR_STATUSES: &[u16] = &[400, 401, 403, 404, 405, 409, 419, 429, 500, 503];

pub fn register_openapi_operations(
    provider: laravel_openapi::OpenApiServiceProvider,
) -> laravel_openapi::OpenApiServiceProvider {
    let api_paths: Vec<String> = inventory::iter::<RouteRegistration>
        .into_iter()
        .filter(|registration| registration.group == RouteGroup::Api)
        .map(|registration| registration.path.to_owned())
        .collect();

    inventory::iter::<RouteRegistration>()
        .fold(provider, |provider, registration| (registration.openapi)(provider))
        .with_document_transformers(move |document| {
            // Use the application root as the server.
            document.servers.clear();
            document.add_server("/", "");

            // Register the shared error schema.
            document.schemas.entry("ErrorResponse".to_owned()).or_insert_with(|| {
                serde_json::json!({
                    "type": "object",
                    "properties": {
                        "message": {
                            "type": "string"
                        }
                    },
                    "required": ["message"]
                })
            });

            // Register the shared validation error schema.
            document
                .schemas
                .entry("ValidationErrorResponse".to_owned())
                .or_insert_with(|| {
                    serde_json::json!({
                        "type": "object",
                        "properties": {
                            "message": {
                                "type": "string"
                            },
                            "errors": {
                                "type": "object",
                                "additionalProperties": {
                                    "type": "array",
                                    "items": {
                                        "type": "string"
                                    }
                                }
                            }
                        },
                        "required": ["message", "errors"]
                    })
                });

            // Attach common error responses to every operation.
            for operation in document.operations_mut() {
                for status in COMMON_ERROR_STATUSES {
                    operation.responses.entry(status.to_string()).or_insert_with(|| {
                        serde_json::json!({
                            "description": "The request failed.",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "$ref": "#/components/schemas/ErrorResponse"
                                    }
                                }
                            }
                        })
                    });
                }

                // Validation failures have their own response schema.
                operation.responses.entry("422".to_owned()).or_insert_with(|| {
                    serde_json::json!({
                        "description": "The request failed validation.",
                        "content": {
                            "application/json": {
                                "schema": {
                                    "$ref": "#/components/schemas/ValidationErrorResponse"
                                }
                            }
                        }
                    })
                });
            }

            // Prefix API routes, leaving Web routes untouched.
            for path in &api_paths {
                if let Some(operations) = document.paths.shift_remove(path) {
                    document.paths.insert(format!("/api{path}"), operations);
                }
            }

            // `inventory` yields routes in link order, which changes between builds, so sort to
            // keep the exported spec and generated types stable.
            document.paths.sort_keys();
            for operations in document.paths.values_mut() {
                operations.sort_keys();
            }
            document.schemas.sort_keys();
        })
}
