use std::path::PathBuf;

use app::log_drain::drain;
use laravel::storage;
use laravel::testing::prelude::*;

fn log_folder() -> PathBuf {
    std::env::temp_dir().join(format!("paperless-log-drain-{}", std::process::id()))
}

fn with_log_folder() -> Application {
    app::testing::configure()
        .with_envs([
            ("LOG_DRAIN_SOURCE", log_folder().to_str().unwrap()),
            ("LOG_DRAIN_DAYS", "90"),
        ])
        .create()
}

fn write(relative: &str, contents: &str) {
    let path = log_folder().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

#[laravel::test(app = with_log_folder)]
async fn log_files_are_copied_once_each_change_and_kept_for_the_retention(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let today = "2026-12-20".parse()?;
    let _ = std::fs::remove_dir_all(log_folder());
    write("app/laravel.2026-12-20.log", "{\"level\":\"error\"}\n");
    write("queue/laravel.2026-12-19.log", "{\"level\":\"warn\"}\n");
    write("queue/notes.txt", "not a log");
    // Past the 90 days: never copied.
    write("app/laravel.2026-09-01.log", "{\"level\":\"error\"}\n");

    let drained = drain(today).await?;
    assert_eq!(
        drained.copied,
        ["logs/app/laravel.2026-12-20.log", "logs/queue/laravel.2026-12-19.log"]
    );
    assert_eq!(
        storage::get("logs/app/laravel.2026-12-20.log").await?,
        b"{\"level\":\"error\"}\n".to_vec()
    );

    // Nothing new: nothing copied.
    let drained = drain(today).await?;
    assert!(drained.copied.is_empty());
    assert_eq!(drained.unchanged, 2);

    // New lines: copied again, whole.
    write(
        "app/laravel.2026-12-20.log",
        "{\"level\":\"error\"}\n{\"level\":\"warn\"}\n",
    );
    assert_eq!(drain(today).await?.copied, ["logs/app/laravel.2026-12-20.log"]);

    // The bucket's copies past the retention go; other keys stay.
    storage::put("logs/app/laravel.2026-09-20.log", "old").await?;
    storage::put("logs/app/laravel.2026-09-21.log", "kept").await?;
    let drained = drain(today).await?;
    assert_eq!(drained.expired, ["logs/app/laravel.2026-09-20.log"]);
    assert!(storage::exists("logs/app/laravel.2026-09-21.log").await?);

    std::fs::remove_dir_all(log_folder())?;
    Ok(())
}
