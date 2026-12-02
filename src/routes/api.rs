use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::documents;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.post("/webhooks/rustfs", documents::upload_end::handler);
}
