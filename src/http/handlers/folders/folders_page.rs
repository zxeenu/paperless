use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct FoldersPageProps {
    pub title: String,
}

/// The organization's folders. Placeholder: no data yet.
#[get(path = "/folders", group = Web, props = FoldersPageProps)]
pub async fn handler() -> Page {
    inertia::render(
        "Folders/Index",
        FoldersPageProps {
            title: "Folders".to_string(),
        },
    )
}
