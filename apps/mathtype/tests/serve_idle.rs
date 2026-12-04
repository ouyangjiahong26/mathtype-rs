//! The bridge serves on demand: when the add-in starts it with `--idle`, the
//! process exits by itself after the idle window with no requests, and a
//! request inside the window keeps it alive past the original deadline.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn spawn_bridge(port: u16, idle_seconds: u64) -> Child {
    // Keep the discovery file out of the user's real data directory; each bridge gets its
    // own, the same isolation multiple users have.
    let data_dir = std::env::temp_dir().join(format!(
        "mathtype-rs-serve-idle-{}-{port}",
        std::process::id()
    ));
    std::fs::create_dir_all(&data_dir).expect("the test data directory");
    Command::new(env!("CARGO_BIN_EXE_mathtype-rs"))
        .args([
            "--serve",
            &port.to_string(),
            "--idle",
            &idle_seconds.to_string(),
        ])
        .env("XDG_DATA_HOME", &data_dir)
        .env("APPDATA", &data_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the bridge binary is built")
}

/// A port nothing is listening on, asked from the OS so parallel test runs do not collide.
fn free_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .expect("bind a probe socket")
        .local_addr()
        .expect("probe address")
        .port()
}

fn health(port: u16) -> bool {
    let address = format!("127.0.0.1:{port}");
    std::net::TcpStream::connect(address.as_str()).is_ok()
}

fn wait_until(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if predicate() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    predicate()
}

#[test]
fn an_idle_bridge_exits_by_itself() {
    let port = free_port();
    let mut child = spawn_bridge(port, 2);
    assert!(
        wait_until(|| health(port), Duration::from_secs(10)),
        "the bridge should come up"
    );
    assert!(
        wait_until(
            || child.try_wait().expect("bridge status").is_some(),
            Duration::from_secs(10)
        ),
        "the bridge should exit by itself after the idle window"
    );
}

#[test]
fn a_request_keeps_the_bridge_alive_past_the_first_deadline() {
    let port = free_port();
    let mut child = spawn_bridge(port, 2);
    assert!(
        wait_until(|| health(port), Duration::from_secs(10)),
        "the bridge should come up"
    );
    // Wait half the idle window, then refresh it with a request.
    std::thread::sleep(Duration::from_secs(1));
    assert!(health(port), "the health request should connect");
    // The original deadline (start + 2s) has passed; the refresh pushes the exit to
    // request + 2s, so the process must still be alive at 2.5s.
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        child.try_wait().expect("bridge status").is_none(),
        "a recent request should keep the bridge alive"
    );
    assert!(
        wait_until(
            || child.try_wait().expect("bridge status").is_some(),
            Duration::from_secs(10)
        ),
        "the bridge should still exit once the refreshed window lapses"
    );
}

#[test]
fn a_malformed_idle_value_is_a_usage_error_not_a_resident_bridge() {
    // `--idle 900s` does not parse: the bridge must refuse rather than quietly run forever.
    let output = Command::new(env!("CARGO_BIN_EXE_mathtype-rs"))
        .args(["--serve", "0", "--idle", "900s"])
        .output()
        .expect("the bridge binary is built");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--idle"), "{stderr}");
}
