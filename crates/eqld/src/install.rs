use crate::config::{Config, LogReaderConfig};
use crate::lock::{Lock, LockError};
use crate::tools::{self, Runner};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    Already(Runner),
    Fresh(Runner),
}

impl Installed {
    pub fn runner(&self) -> &Runner {
        match self {
            Installed::Already(runner) | Installed::Fresh(runner) => runner,
        }
    }
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// Who wants the install: the daemon runs nothing it cannot check, a person at
/// the command line may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    Daemon,
    Person,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub release_url: String,
    pub asset: String,
    pub sha256: Option<String>,
}

impl Source {
    pub fn new(settings: &LogReaderConfig) -> Result<Self, InstallError> {
        Self::pinned_by(settings, tools::OWN_SHA256)
    }

    fn pinned_by(settings: &LogReaderConfig, own: Option<&str>) -> Result<Self, InstallError> {
        let asked = settings.version();
        let ours = settings.repo() == tools::DEFAULT_REPO
            && (asked == tools::DEFAULT_VERSION || asked == tools::OWN_TAG);
        let own = own.filter(|hash| ours && !hash.is_empty());
        let version = if own.is_some() { tools::OWN_TAG } else { asked };
        Ok(Self {
            release_url: tools::release_api_url(settings.repo(), version),
            asset: tools::asset_name(version).ok_or(InstallError::UnsupportedPlatform)?,
            sha256: settings.sha256.as_deref().or(own).map(str::to_string),
        })
    }
}

pub async fn run(config: &Config, args: &[String]) -> Result<(), InstallError> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("usage: eqld [config.toml] install-tools [--force]");
        return Ok(());
    }
    let force = args.iter().any(|arg| arg == "--force");
    let installed = ensure(
        &config.tools.log_reader,
        &config.state_path(),
        Caller::Person,
        force,
    )
    .await?;
    match installed {
        Installed::Already(runner) => {
            println!("already installed: {}", runner.program().display())
        }
        Installed::Fresh(runner) => println!("installed: {}", runner.program().display()),
    }
    Ok(())
}

pub async fn ensure(
    settings: &LogReaderConfig,
    state_path: &Path,
    caller: Caller,
    force: bool,
) -> Result<Installed, InstallError> {
    let lock_path = state_path.with_file_name("install.lock");
    let _lock = Lock::acquire(&lock_path, false).map_err(|err| match err {
        LockError::Held { path, .. } => InstallError::Busy(path),
        other => InstallError::Lock(other),
    })?;

    if !force {
        if let Some(runner) = Runner::discover(settings.exe.as_deref()) {
            tracing::info!(at = %runner.program().display(), "log reader already installed");
            return Ok(Installed::Already(runner));
        }
    }

    let source = Source::new(settings)?;
    if source.sha256.is_none() {
        if caller == Caller::Daemon {
            return Err(InstallError::NoHash);
        }
        tracing::warn!(
            from = %source.release_url,
            "no SHA-256 is known for this package: installing it unchecked"
        );
    }
    let state_dir = lock_path.parent().filter(|dir| *dir != Path::new(""));
    fetch(&source, state_dir.unwrap_or(Path::new("."))).await?;

    match Runner::discover(settings.exe.as_deref()) {
        Some(runner) => {
            tracing::info!(at = %runner.program().display(), "log reader installed");
            Ok(Installed::Fresh(runner))
        }
        None => Err(InstallError::NotFoundAfterInstall),
    }
}

/// Downloads the package into a private directory under `state_dir`, checks it
/// and runs its installer. The caller holds the install lock.
pub async fn fetch(source: &Source, state_dir: &Path) -> Result<(), InstallError> {
    let client = reqwest::Client::builder()
        .user_agent("eqld")
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(InstallError::Client)?;

    let url = source.release_url.clone();
    let wanted = &source.asset;
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|source| InstallError::Request {
            url: url.clone(),
            source,
        })?;
    if !response.status().is_success() {
        return Err(InstallError::Release {
            url,
            status: response.status(),
        });
    }
    let release: Release = response
        .json()
        .await
        .map_err(|source| InstallError::Request {
            url: url.clone(),
            source,
        })?;

    let asset = pick_asset(&release.assets, wanted).ok_or_else(|| InstallError::MissingAsset {
        wanted: wanted.clone(),
        tag: release.tag_name.clone(),
        available: release.assets.iter().map(|a| a.name.clone()).collect(),
    })?;

    tracing::info!(asset = %asset.name, bytes = asset.size, tag = %release.tag_name, "downloading log reader");
    let download = |source| InstallError::Request {
        url: asset.browser_download_url.clone(),
        source,
    };
    let bytes = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(download)?
        .bytes()
        .await
        .map_err(download)?;
    verify(&bytes, asset.size, source.sha256.as_deref())?;

    let state_dir = std::path::absolute(state_dir).map_err(InstallError::Io)?;
    let work = WorkDir::create(&state_dir).map_err(InstallError::Io)?;
    let path = work.0.join("package").with_extension(extension(wanted));
    std::fs::write(&path, &bytes).map_err(InstallError::Io)?;
    install_asset(&path).await
}

fn extension(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, extension)| extension)
}

fn verify(bytes: &[u8], size: u64, sha256: Option<&str>) -> Result<(), InstallError> {
    let got = bytes.len() as u64;
    if got != size {
        return Err(InstallError::WrongSize { want: size, got });
    }
    let Some(want) = sha256.map(str::trim) else {
        return Ok(());
    };
    let got = crate::daemon::bytes_hash(bytes);
    if !got.eq_ignore_ascii_case(want) {
        return Err(InstallError::WrongHash {
            want: want.to_string(),
            got,
        });
    }
    Ok(())
}

struct WorkDir(PathBuf);

impl WorkDir {
    const PREFIX: &'static str = "install-";

    fn create(state_dir: &Path) -> std::io::Result<Self> {
        for entry in std::fs::read_dir(state_dir)?.flatten() {
            let ours = entry
                .file_name()
                .to_string_lossy()
                .starts_with(Self::PREFIX);
            if ours && entry.file_type()?.is_dir() {
                std::fs::remove_dir_all(entry.path())?;
            }
        }
        let path = state_dir.join(format!("{}{}", Self::PREFIX, std::process::id()));
        #[allow(unused_mut)]
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(err) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!(path = %self.0.display(), %err, "cannot remove the install directory");
        }
    }
}

fn pick_asset<'a>(assets: &'a [Asset], wanted: &str) -> Option<&'a Asset> {
    assets
        .iter()
        .find(|asset| asset.name == wanted)
        .or_else(|| assets.iter().find(|asset| same_shape(&asset.name, wanted)))
}

/// Upstream's tag and asset versions drift (tag `v2.0` ships `…-2.0.1-linux…`),
/// so fall back to matching the prefix and extension rather than the exact name.
fn same_shape(name: &str, wanted: &str) -> bool {
    let split = |value: &str| -> (String, String) {
        let stem = value.split('-').next().unwrap_or("").to_string();
        let ext = value
            .rsplit_once('.')
            .map(|(_, e)| e.to_string())
            .unwrap_or_default();
        (stem, ext)
    };
    split(name) == split(wanted)
}

async fn install_asset(path: &Path) -> Result<(), InstallError> {
    let status = if cfg!(windows) {
        let mut command = tokio::process::Command::new(path);
        command.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command.status().await
    } else {
        let dir = path.parent().unwrap_or(Path::new(".")).join("unpacked");
        std::fs::create_dir(&dir).map_err(InstallError::Io)?;
        let untar = tokio::process::Command::new("tar")
            .arg("-xzf")
            .arg(path)
            .arg("-C")
            .arg(&dir)
            .status()
            .await
            .map_err(InstallError::Spawn)?;
        if !untar.success() {
            return Err(InstallError::Unpack(untar.code()));
        }
        let script = find_installer(&dir).ok_or(InstallError::NoInstallScript)?;
        tokio::process::Command::new("sh")
            .arg(&script)
            .current_dir(script.parent().unwrap_or(&dir))
            .status()
            .await
    };
    let status = status.map_err(InstallError::Spawn)?;
    if !status.success() {
        return Err(InstallError::Installer(status.code()));
    }
    Ok(())
}

fn find_installer(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("install.sh");
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let nested = entry.path().join("install.sh");
        nested.is_file().then_some(nested)
    })
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("no upstream package exists for this platform")]
    UnsupportedPlatform,
    #[error("building the http client: {0}")]
    Client(#[source] reqwest::Error),
    #[error("requesting {url}: {source}")]
    Request {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("release lookup {url} returned {status}")]
    Release {
        url: String,
        status: reqwest::StatusCode,
    },
    #[error("release {tag} has no asset like {wanted}; it has {available:?}")]
    MissingAsset {
        wanted: String,
        tag: String,
        available: Vec<String>,
    },
    #[error("io: {0}")]
    Io(#[source] std::io::Error),
    #[error("spawning the installer: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("unpacking the archive failed with {0:?}")]
    Unpack(Option<i32>),
    #[error("the archive has no install.sh")]
    NoInstallScript,
    #[error("the installer exited with {0:?}")]
    Installer(Option<i32>),
    #[error("the installer ran but nothing was found afterwards")]
    NotFoundAfterInstall,
    #[error("another install is running ({0} is held)")]
    Busy(PathBuf),
    #[error("install lock: {0}")]
    Lock(#[source] LockError),
    #[error(
        "no SHA-256 is known for the log reader, so it is not installed unattended: \
         use a released eqld with the default repo and version, set \
         [tools.log_reader] sha256, or run install-tools"
    )]
    NoHash,
    #[error("the download has {got} bytes, the release says {want}; not installed")]
    WrongSize { want: u64, got: u64 },
    #[error("the download has SHA-256 {got}, expected {want}; not installed")]
    WrongHash { want: String, got: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.to_string(),
            browser_download_url: format!("https://example.com/{name}"),
            size: 1,
        }
    }

    fn settings(text: &str) -> LogReaderConfig {
        toml::from_str(text).unwrap()
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn only_our_own_release_is_covered_by_the_built_in_hash() {
        let own = Some("abc");
        let ours = Source::pinned_by(&settings(""), own).unwrap();
        assert_eq!(ours.sha256.as_deref(), own);
        assert!(ours.release_url.ends_with(tools::OWN_TAG));

        let tagged = format!("version = \"{}\"", tools::OWN_TAG);
        assert_eq!(Source::pinned_by(&settings(&tagged), own).unwrap(), ours);

        for other in ["repo = \"someone/else\"", "version = \"v0.1.0\""] {
            let source = Source::pinned_by(&settings(other), own).unwrap();
            assert_eq!(source.sha256, None, "{other}");
            let pinned = Source::pinned_by(&settings(&format!("{other}\nsha256 = \"def\"")), own);
            assert_eq!(pinned.unwrap().sha256.as_deref(), Some("def"), "{other}");
        }

        let local = Source::pinned_by(&settings(""), None).unwrap();
        assert_eq!(local.sha256, None);
        assert!(
            local.release_url.ends_with("/latest"),
            "a local build's tag may not exist"
        );
    }

    #[test]
    fn a_package_must_match_its_size_and_hash() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify(b"abc", 3, Some(hash)).is_ok());
        assert!(verify(b"abc", 3, Some(&hash.to_uppercase())).is_ok());
        assert!(verify(b"abc", 3, None).is_ok());
        assert!(matches!(
            verify(b"abc", 4, Some(hash)),
            Err(InstallError::WrongSize { want: 4, got: 3 })
        ));
        assert!(matches!(
            verify(b"abd", 3, Some(hash)),
            Err(InstallError::WrongHash { .. })
        ));
        assert!(matches!(
            verify(b"abc", 3, Some("")),
            Err(InstallError::WrongHash { .. })
        ));
    }

    #[test]
    fn an_exact_asset_name_wins() {
        let assets = vec![
            asset("EQL-Log-Reader-Setup.exe"),
            asset("eql-log-reader-2.0.1-linux.tar.gz"),
        ];
        assert_eq!(
            pick_asset(&assets, "eql-log-reader-2.0.1-linux.tar.gz")
                .unwrap()
                .name,
            "eql-log-reader-2.0.1-linux.tar.gz"
        );
    }

    #[test]
    fn a_drifted_patch_version_still_matches() {
        let assets = vec![asset("eql-log-reader-2.0.1-linux.tar.gz")];
        assert_eq!(
            pick_asset(&assets, "eql-log-reader-2.0-linux.tar.gz")
                .unwrap()
                .name,
            "eql-log-reader-2.0.1-linux.tar.gz",
            "tag v2.0 ships a 2.0.1 tarball"
        );
    }

    #[test]
    fn an_unrelated_asset_is_not_picked() {
        let assets = vec![asset("neon_hud.rar"), asset("EQL-Log-Reader-Setup.exe")];
        assert!(pick_asset(&assets, "eql-log-reader-2.0.1-linux.tar.gz").is_none());
    }

    /// Our own release carries the daemon beside the log reader, and the
    /// unpinned `latest` has no version to interpolate into the tarball name.
    #[test]
    fn our_release_assets_do_not_shadow_the_log_reader() {
        let assets = vec![
            asset("eqld-windows-x86_64.exe"),
            asset("eqld-macos-aarch64"),
            asset("EQL-Log-Reader-Setup.exe"),
            asset("eql-log-reader-2.0.1-linux.tar.gz"),
        ];
        assert_eq!(
            pick_asset(&assets, "EQL-Log-Reader-Setup.exe")
                .unwrap()
                .name,
            "EQL-Log-Reader-Setup.exe"
        );
        let unpinned = crate::tools::asset_name("latest")
            .and_then(|wanted| pick_asset(&assets, &wanted))
            .map(|asset| asset.name.as_str());
        if cfg!(windows) {
            assert_eq!(unpinned, Some("EQL-Log-Reader-Setup.exe"));
        } else if cfg!(target_os = "linux") {
            assert_eq!(unpinned, Some("eql-log-reader-2.0.1-linux.tar.gz"));
        } else {
            assert_eq!(unpinned, None, "no package exists for this platform");
        }
    }

    #[test]
    fn the_install_script_is_found_at_the_root_or_one_level_down() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_installer(dir.path()), None);

        let nested = dir.path().join("eql-log-reader-2.0.1");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("install.sh"), b"#!/bin/sh\n").unwrap();
        assert_eq!(find_installer(dir.path()), Some(nested.join("install.sh")));

        std::fs::write(dir.path().join("install.sh"), b"#!/bin/sh\n").unwrap();
        assert_eq!(
            find_installer(dir.path()),
            Some(dir.path().join("install.sh")),
            "the root script wins"
        );
    }
}
