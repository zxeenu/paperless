use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    // The upload sandbox's child process checks one file and exits, without the app.
    // Picks the sandbox command; nothing trusts args[0].
    // nosemgrep: rust.lang.security.args.args
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = app::sandbox::run_child(&args) {
        return code;
    }

    let app = app::configure().create();
    if let Some(command) = app::refused_in_production(app.config(), &args) {
        eprintln!("`{command}` drops every table, so it never runs in production.");
        return ExitCode::FAILURE;
    }
    // for route in app.routes().iter() {
    //     println!("{} {} [{}]", route.methods.join("|"), route.uri, route.handler);
    // }
    laravel_openapi::remember_routes(&app);
    app.run()
}
