use laravel::console::{Console, command};

/// Export registered route contracts to TypeScript.
#[command("routes:export")]
async fn export_routes(console: &mut Console) {
    let path = "resources/js/types/routes.d.ts";

    match crate::routes::contracts::export(path) {
        Ok(()) => {
            console.line(format!("Route contracts exported to {path}"));
        }
        Err(error) => {
            console.line(format!("Failed to export route contracts: {error}"));
        }
    }
}
