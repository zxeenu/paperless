//! Closing someone's connections on a real Reverb server, started from the app's own binary, with
//! two members connected over real websockets by `tests/support/reverb_client.mjs`. Needs Node.
//! Run it with `cargo test --test live_reverb -- --ignored`.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use app::live_updates;
use app::models::{Tenant, TenantUser, User};
use laravel::testing::prelude::*;

const APP_ID: &str = "live-test";
const KEY: &str = "live-test-key";
const SECRET: &str = "live-test-secret";

fn port() -> u16 {
    static PORT: OnceLock<u16> = OnceLock::new();
    *PORT.get_or_init(|| {
        TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .port()
    })
}

fn app_with_live_reverb() -> Application {
    let port = port().to_string();
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", APP_ID),
            ("REVERB_APP_KEY", KEY),
            ("REVERB_APP_SECRET", SECRET),
            ("REVERB_HOST", "127.0.0.1"),
            ("REVERB_PORT", port.as_str()),
            ("REVERB_SCHEME", "http"),
        ])
        .create()
}

/// A child process, killed when the test ends however it ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_reverb() -> Running {
    let reverb = Command::new(env!("CARGO_BIN_EXE_paperless"))
        .args(["reverb:start", "--host", "127.0.0.1", "--port", &port().to_string()])
        .envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", APP_ID),
            ("REVERB_APP_KEY", KEY),
            ("REVERB_APP_SECRET", SECRET),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("Reverb starts");

    let started = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port())).is_err() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "Reverb didn't start listening"
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    Running(reverb)
}

#[laravel::test(app = app_with_live_reverb)]
#[ignore = "starts Reverb and needs Node; run with --ignored"]
async fn removing_a_member_closes_their_real_connection_and_no_one_elses(_app: Application) -> laravel::Result<()> {
    let _reverb = start_reverb();
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory().create().await?;
    let removed = User::factory().create().await?;
    let stays = User::factory().create().await?;
    for user in [&admin, &removed, &stays] {
        TenantUser::factory()
            .for_tenant(tenant.id)
            .for_user(user.id)
            .create()
            .await?;
    }
    let removed_id = live_updates::member_id(removed.id);
    let stays_id = live_updates::member_id(stays.id);

    let mut client = Command::new("node")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/reverb_client.mjs"))
        .args([
            &port().to_string(),
            KEY,
            SECRET,
            &format!("presence-tenants.{}.workflows", tenant.id),
            &removed_id,
            &stays_id,
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("Node runs the client");
    let mut lines = BufReader::new(client.stdout.take().expect("its output")).lines();
    let _client = Running(client);
    let mut next_line = move || lines.next().and_then(Result::ok).unwrap_or_default();

    assert_eq!(next_line(), "subscribed", "both members joined the channel");

    TenantUser::remove(tenant.id, removed.id, admin.id).await?;

    assert_eq!(next_line(), format!("closed {removed_id}"));
    assert_eq!(next_line(), format!("still-open {stays_id}"));

    Ok(())
}
