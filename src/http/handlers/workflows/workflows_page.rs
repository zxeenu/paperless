use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowsPageProps {
    pub title: String,
}

/// Every workflow in the organization. Placeholder: no data yet.
#[get(path = "/workflows", group = Web, props = WorkflowsPageProps)]
pub async fn handler() -> Page {
    inertia::render(
        "Workflows/Index",
        WorkflowsPageProps {
            title: "Workflows".to_string(),
        },
    )
}
