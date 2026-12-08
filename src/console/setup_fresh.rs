use std::env;

use laravel::console::{Console, command};
use laravel::process::{OutputKind, Process};

/// Migrate, provision, and seed a fresh development environment.
#[command("setup:fresh")]
async fn setup_fresh(console: &mut Console) -> laravel::Result<()> {
    let binary = env::current_exe()?.to_string_lossy().into_owned();

    let steps: [&[&str]; 6] = [
        &["dev:certs"],
        &["migrate"],
        &["setup"],
        &["setup_dev"],
        &["db:seed", "permissions"],
        &["settings:defaults", "--tenants"],
    ];

    for step in steps {
        console.info(format!("Running {}...", step.join(" ")));

        Process::new(std::iter::once(binary.as_str()).chain(step.iter().copied()))
            .forever()
            .quietly()
            .on_output(|output| match output.kind() {
                OutputKind::Stdout => print!("{}", output.text()),
                OutputKind::Stderr => eprint!("{}", output.text()),
            })
            .run()
            .await?
            .ensure_successful()?;
    }

    console.success("Setup completed!");

    Ok(())
}
