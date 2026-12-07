use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignaturesPageProps {
    pub title: String,
}

/// The signatures waiting on the user and the ones they've given. Placeholder: no data yet.
#[get(path = "/signatures", group = Web, props = SignaturesPageProps)]
pub async fn handler() -> Page {
    inertia::render(
        "Signatures/Index",
        SignaturesPageProps {
            title: "Signatures".to_string(),
        },
    )
}
