use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let app = app::configure().create();
    // for route in app.routes().iter() {
    //     println!("{} {} [{}]", route.methods.join("|"), route.uri, route.handler);
    // }
    laravel_openapi::remember_routes(&app);
    app.run()
}
