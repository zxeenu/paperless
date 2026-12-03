use laravel::prelude::*;

use crate::http::handlers::{dashboard, documents};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::index::handler);

    route.get("/documents", documents::index::handler);
    route.post("/documents/upload/start", documents::upload_start::handler);
    route.get("/documents/{document}/download-link", documents::download_link::handler);

    route.fallback(async || laravel::abort(404));
}
