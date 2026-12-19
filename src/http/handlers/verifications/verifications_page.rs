use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::User;

#[derive(Serialize, schemars::JsonSchema)]
pub struct VerificationsPageProps {
    pub title: String,
}

/// Checking a PDF from inside the organization, with details of its workflows the member may see.
#[get(path = "/verifications", group = Web, props = VerificationsPageProps)]
pub async fn handler(_user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Verifications/Index",
        VerificationsPageProps {
            title: "Check a PDF".to_string(),
        },
    ))
}
