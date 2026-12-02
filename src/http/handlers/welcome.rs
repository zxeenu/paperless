use laravel::inertia::{self, Page};
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export)]
pub struct WelcomeProps {
    pub laravel_version: String,
    pub welcome_text: String,
    pub title: String,
}

pub async fn show() -> Page {
    let props = WelcomeProps {
        laravel_version: laravel::VERSION.to_string(),
        welcome_text: "Hello World I am finally here!".to_string(),
        title: "Overview".to_string(),
    };

    inertia::render("Welcome", props)
}
