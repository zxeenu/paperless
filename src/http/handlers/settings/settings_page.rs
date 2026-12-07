use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct SettingsPageProps {
    pub title: String,
}

/// Account and organization preferences. Placeholder: nothing is saved yet.
#[get(path = "/settings", group = Web, props = SettingsPageProps)]
pub async fn handler() -> Page {
    inertia::render(
        "Settings/Index",
        SettingsPageProps {
            title: "Settings".to_string(),
        },
    )
}
