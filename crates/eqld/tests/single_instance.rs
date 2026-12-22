use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
};

const EXE: &str = env!("CARGO_BIN_EXE_eqld");

fn harness(dir: &Path) -> PathBuf {
    let config = dir.join("eqld.toml");
    std::fs::write(
        &config,
        format!(
            r#"
            [game]
            root = {root}
            poll_secs = 1
            [api]
            url = "http://127.0.0.1:1"
            token = "t"
            [state]
            path = {state}
            "#,
            root = toml::Value::from(dir.to_str().unwrap()),
            state = toml::Value::from(dir.join("state.json").to_str().unwrap()),
        ),
    )
    .unwrap();
    config
}

/// A daemon that holds the lock: it says so in its first own line.
struct Running {
    child: Child,
    said: BufReader<ChildStdout>,
}

impl Running {
    fn start(config: &Path, args: &[&str]) -> Self {
        let mut child = Command::new(EXE)
            .arg(config)
            .args(args)
            .env("RUST_LOG", "info")
            .env("NO_COLOR", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let said = BufReader::new(child.stdout.take().unwrap());
        let mut running = Self { child, said };
        let mut line = String::new();
        while !line.contains("eqld starting") {
            line.clear();
            let read = running.said.read_line(&mut line).unwrap();
            assert!(read > 0, "the daemon ended before it started");
        }
        running
    }

    fn id(&self) -> u32 {
        self.child.id()
    }

    fn kill(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn holder(lock: &Path) -> u32 {
    let holder: eqld::lock::Holder = serde_json::from_slice(&std::fs::read(lock).unwrap()).unwrap();
    holder.pid
}

fn try_start(config: &Path, args: &[&str]) -> std::process::Output {
    Command::new(EXE)
        .arg(config)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

#[test]
fn a_second_daemon_refuses_to_start_while_the_first_holds_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let config = harness(dir.path());
    let lock = dir.path().join(eqld::lock::FILE_NAME);

    let first = Running::start(&config, &[]);

    let second = try_start(&config, &[]);
    assert!(!second.status.success(), "the second instance kept running");
    let complaint = String::from_utf8_lossy(&second.stderr);
    assert!(
        complaint.contains(&first.id().to_string()),
        "the refusal must name the pid that holds it: {complaint}"
    );
    assert!(complaint.contains("--force"), "{complaint}");
    assert_eq!(holder(&lock), first.id(), "the live lock is untouched");
}

#[test]
fn a_lock_left_behind_by_a_killed_daemon_does_not_block_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let config = harness(dir.path());
    let lock = dir.path().join(eqld::lock::FILE_NAME);

    let mut killed = Running::start(&config, &[]);
    killed.kill();
    assert!(lock.exists(), "a hard kill leaves the file behind");

    let next = Running::start(&config, &[]);
    assert_eq!(holder(&lock), next.id());
}

#[test]
fn a_lock_naming_a_live_eqld_that_does_not_hold_it_is_stale() {
    let other = tempfile::tempdir().unwrap();
    let live = Running::start(&harness(other.path()), &[]);

    let dir = tempfile::tempdir().unwrap();
    let config = harness(dir.path());
    let lock = dir.path().join(eqld::lock::FILE_NAME);
    std::fs::copy(other.path().join(eqld::lock::FILE_NAME), &lock).unwrap();
    assert_eq!(holder(&lock), live.id());

    let next = Running::start(&config, &[]);
    assert_eq!(holder(&lock), next.id());
}

#[test]
fn force_starts_anyway_and_the_loser_leaves_the_lock_alone() {
    let dir = tempfile::tempdir().unwrap();
    let config = harness(dir.path());
    let lock = dir.path().join(eqld::lock::FILE_NAME);

    let mut first = Running::start(&config, &[]);
    let forced = Running::start(&config, &["--force"]);
    assert_eq!(holder(&lock), forced.id());

    first.kill();
    assert!(
        lock.exists(),
        "the instance that lost the lock must not delete the winner's"
    );
}

#[cfg(unix)]
#[test]
fn a_daemon_that_shuts_down_cleanly_releases_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let config = harness(dir.path());
    let lock = dir.path().join(eqld::lock::FILE_NAME);

    let mut running = Running::start(&config, &[]);
    let asked = Command::new("kill")
        .args(["-INT", &running.id().to_string()])
        .status()
        .unwrap();
    assert!(asked.success());
    assert!(running.child.wait().unwrap().success());
    assert!(!lock.exists());

    Running::start(&config, &[]);
    assert!(lock.exists(), "and the next one starts");
}
