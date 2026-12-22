use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions, TryLockError},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

pub const FILE_NAME: &str = "eqld.lock";

pub fn default_path(state_path: &Path) -> PathBuf {
    state_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join(FILE_NAME))
        .unwrap_or_else(|| PathBuf::from(FILE_NAME))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    pub pid: u32,
    pub name: String,
}

fn process_name(pid: u32) -> Option<String> {
    let pid = sysinfo::Pid::from_u32(pid);
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    let process = system.process(pid)?;
    Some(process.name().to_string_lossy().into_owned())
}

fn me() -> Holder {
    let pid = std::process::id();
    Holder {
        pid,
        name: process_name(pid).unwrap_or_else(|| "eqld".to_string()),
    }
}

/// An advisory lock held on the file for the process lifetime: the kernel
/// drops it when the process dies, whatever its PID namespace. The holder
/// written into the file is only there to name it in a refusal.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
    holder: Holder,
    file: File,
}

impl Lock {
    /// `force` takes the path from a live holder by replacing the file, for a
    /// rig whose holder is not ours to stop.
    pub fn acquire(path: &Path, force: bool) -> Result<Self, LockError> {
        let io = |source| LockError::Io(path.to_path_buf(), source);
        let holder = me();
        let body = serde_json::to_vec(&holder).map_err(LockError::Encode)?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .map_err(|source| LockError::Io(parent.to_path_buf(), source))?;
        }

        for _ in 0..3 {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)
                .map_err(io)?;
            match file.try_lock() {
                Ok(()) => {
                    if !is_at(path, &file) {
                        continue;
                    }
                    if let Some(previous) = read_holder(&file) {
                        tracing::warn!(
                            path = %path.display(),
                            pid = previous.pid,
                            "the lock is stale, taking it over"
                        );
                    }
                    write_holder(&file, &body).map_err(io)?;
                    return Ok(Self {
                        path: path.to_path_buf(),
                        holder,
                        file,
                    });
                }
                Err(TryLockError::WouldBlock) => {
                    if !is_at(path, &file) {
                        continue;
                    }
                    let existing = std::fs::File::open(path)
                        .ok()
                        .and_then(|file| read_holder(&file));
                    if !force {
                        return Err(LockError::Held {
                            path: path.to_path_buf(),
                            holder: existing,
                        });
                    }
                    tracing::warn!(
                        path = %path.display(),
                        pid = ?existing.map(|holder| holder.pid),
                        "--force: taking the lock from its holder"
                    );
                    match std::fs::remove_file(path) {
                        Ok(()) => {}
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                        Err(err) => return Err(io(err)),
                    }
                }
                Err(TryLockError::Error(err)) => return Err(io(err)),
            }
        }
        Err(LockError::Contended(path.to_path_buf()))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn holder(&self) -> &Holder {
        &self.holder
    }
}

impl Drop for Lock {
    /// Removes the file only while the path is still ours, so a lock taken
    /// over with `--force` survives this one's exit. Windows keeps the file:
    /// the lock, not the file, is what counts.
    fn drop(&mut self) {
        if cfg!(unix) && is_at(&self.path, &self.file) {
            if let Err(err) = std::fs::remove_file(&self.path) {
                if err.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(path = %self.path.display(), %err, "cannot release the lock");
                }
            }
        }
    }
}

fn read_holder(file: &File) -> Option<Holder> {
    let mut bytes = Vec::new();
    let mut reader = file;
    reader.seek(SeekFrom::Start(0)).ok()?;
    reader.read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_holder(file: &File, body: &[u8]) -> std::io::Result<()> {
    file.set_len(0)?;
    let mut writer = file;
    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(body)?;
    writer.flush()
}

/// Whether `path` still names the file we opened, rather than one that
/// replaced it after a `--force` or a release.
#[cfg(unix)]
fn is_at(path: &Path, file: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(path), file.metadata()) {
        (Ok(at_path), Ok(ours)) => at_path.dev() == ours.dev() && at_path.ino() == ours.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn is_at(path: &Path, _file: &File) -> bool {
    path.exists()
}

fn describe(holder: &Option<Holder>) -> String {
    holder
        .as_ref()
        .map(|holder| format!(" as pid {} ({})", holder.pid, holder.name))
        .unwrap_or_default()
}

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error(
        "another eqld is already running{}; \
         stop it, or start with --force to take {path} from it",
        describe(.holder)
    )]
    Held {
        path: PathBuf,
        holder: Option<Holder>,
    },
    #[error("{0} keeps being retaken by another instance; nothing was started")]
    Contended(PathBuf),
    #[error("encoding the lock: {0}")]
    Encode(#[source] serde_json::Error),
    #[error("{0}: {1}")]
    Io(PathBuf, #[source] std::io::Error),
}
