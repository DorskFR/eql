#![cfg(target_os = "linux")]

use axum::{routing::get, Json, Router};
use eqld::{
    config::LogReaderConfig,
    daemon::bytes_hash,
    install::{ensure, fetch, Caller, InstallError, Source},
    lock::Lock,
};
use serde_json::json;
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

const ASSET: &str = "eql-log-reader-9.9-linux.tar.gz";

struct Rig {
    dir: tempfile::TempDir,
    package: Vec<u8>,
}

impl Rig {
    /// A package whose installer writes the mode of its private directory.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("eql-log-reader-9.9");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(dir.path().join("state")).unwrap();
        std::fs::write(
            root.join("install.sh"),
            format!("stat -c %a ../.. > {}\n", dir.path().join("ran").display()),
        )
        .unwrap();
        let tarball = dir.path().join("package.tar.gz");
        let packed = std::process::Command::new("tar")
            .arg("-czf")
            .arg(&tarball)
            .arg("-C")
            .arg(dir.path())
            .arg("eql-log-reader-9.9")
            .status()
            .unwrap();
        assert!(packed.success());
        let package = std::fs::read(&tarball).unwrap();
        Self { dir, package }
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    fn ran(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.path().join("ran")).ok()
    }

    async fn source(&self, size: usize, sha256: Option<String>) -> Source {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let release = json!({
            "tag_name": "v9.9",
            "assets": [{ "name": ASSET, "browser_download_url": format!("{base}/package"), "size": size }],
        });
        let package = self.package.clone();
        let app = Router::new()
            .route("/release", get(|| async move { Json(release) }))
            .route("/package", get(|| async move { package }));
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Source {
            release_url: format!("{base}/release"),
            asset: ASSET.into(),
            sha256,
        }
    }
}

fn is_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).unwrap().next().is_none()
}

#[tokio::test]
async fn a_checked_package_is_installed_from_a_private_directory_that_is_removed() {
    let rig = Rig::new();
    let source = rig
        .source(rig.package.len(), Some(bytes_hash(&rig.package)))
        .await;
    fetch(&source, &rig.state()).await.unwrap();
    assert_eq!(rig.ran().as_deref(), Some("700\n"));
    assert!(is_empty(&rig.state()));
}

/// The installer runs from its own directory, where a relative path to it
/// would lead nowhere.
#[tokio::test]
async fn a_relative_state_directory_works() {
    let rig = Rig::new();
    let source = rig
        .source(rig.package.len(), Some(bytes_hash(&rig.package)))
        .await;
    let state = tempfile::tempdir_in(".").unwrap();
    let relative = Path::new(state.path().file_name().unwrap());
    fetch(&source, relative).await.unwrap();
    assert!(rig.ran().is_some());
    assert!(is_empty(relative));
}

#[tokio::test]
async fn a_package_that_is_not_the_released_one_is_never_run() {
    let rig = Rig::new();
    let source = rig
        .source(rig.package.len(), Some(bytes_hash(b"the real one")))
        .await;
    assert!(matches!(
        fetch(&source, &rig.state()).await,
        Err(InstallError::WrongHash { .. })
    ));

    let source = rig
        .source(rig.package.len() + 1, Some(bytes_hash(&rig.package)))
        .await;
    assert!(matches!(
        fetch(&source, &rig.state()).await,
        Err(InstallError::WrongSize { .. })
    ));
    assert_eq!(rig.ran(), None);
    assert!(is_empty(&rig.state()));
}

#[tokio::test]
async fn a_script_left_by_an_earlier_install_is_not_run() {
    let rig = Rig::new();
    let planted = rig.dir.path().join("planted");
    let stale = rig
        .state()
        .join(format!("install-{}", std::process::id()))
        .join("unpacked");
    std::fs::create_dir_all(&stale).unwrap();
    std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::fs::write(
        stale.join("install.sh"),
        format!("touch {}\n", planted.display()),
    )
    .unwrap();

    let source = rig
        .source(rig.package.len(), Some(bytes_hash(&rig.package)))
        .await;
    fetch(&source, &rig.state()).await.unwrap();
    assert!(rig.ran().is_some());
    assert!(!planted.exists());
}

fn missing_reader(dir: &Path) -> LogReaderConfig {
    LogReaderConfig {
        exe: Some(dir.join("nowhere")),
        repo: Some("someone/else".into()),
        ..LogReaderConfig::default()
    }
}

#[tokio::test]
async fn the_daemon_does_not_install_what_it_cannot_check() {
    let dir = tempfile::tempdir().unwrap();
    let refused = ensure(
        &missing_reader(dir.path()),
        &dir.path().join("state.json"),
        Caller::Daemon,
        false,
    )
    .await;
    assert!(matches!(refused, Err(InstallError::NoHash)), "{refused:?}");
}

#[tokio::test]
async fn a_second_install_is_refused_while_one_runs() {
    let dir = tempfile::tempdir().unwrap();
    let _running = Lock::acquire(&dir.path().join("install.lock"), false).unwrap();
    let refused = ensure(
        &missing_reader(dir.path()),
        &dir.path().join("state.json"),
        Caller::Person,
        true,
    )
    .await;
    assert!(matches!(refused, Err(InstallError::Busy(_))), "{refused:?}");
}
