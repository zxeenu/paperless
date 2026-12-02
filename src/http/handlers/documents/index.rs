use laravel::inertia::{self, Page};
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, rename = "DocumentListProps")]
pub struct ListProps {
    pub laravel_version: String,
    pub welcome_text: String,
    pub title: String,
}

pub async fn handler() -> Page {
    let props = ListProps {
        laravel_version: laravel::VERSION.to_string(),
        welcome_text: "Hello World I am finally here!".to_string(),
        title: "Documents".to_string(),
    };

    inertia::render("Documents", props)
}
