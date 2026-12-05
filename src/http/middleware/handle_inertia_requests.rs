use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

pub struct HandleInertiaRequests;

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct SharedPageProps {
    pub name: String,
    pub status: Option<String>,
    pub environment: String,
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let environment = &laravel::config().app.env.to_string();

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            environment => environment
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
