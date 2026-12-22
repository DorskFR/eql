use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub files: BTreeMap<String, FileState>,
    #[serde(default)]
    pub logs: BTreeMap<String, LogState>,
    #[serde(default)]
    pub harvest: BTreeMap<String, FileState>,
    /// Where icon uploads were recorded before `Icons` had its own file; only
    /// carried along until `upload-icons` has taken it over.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    icons: BTreeMap<String, FileState>,
    #[serde(default)]
    pub fights: BTreeMap<String, FightsState>,
    #[serde(default)]
    pub skin: Option<SkinState>,
    #[serde(default)]
    pub exports: BTreeMap<String, ExportState>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportState {
    pub digest: String,
    pub name: Option<String>,
    pub exported_at: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinState {
    pub layout: String,
    pub name: Option<String>,
    pub digest: String,
    #[serde(default)]
    pub ini_digest: Option<String>,
    pub installed: String,
    pub installed_at: Option<i64>,
}

/// How far into a log's fight history has been accepted, keyed by log file.
/// Fights accumulate on the server, so this is the only thing stopping a tick
/// from re-sending the whole log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightsState {
    pub last_start_wall_ms: i64,
    pub uploaded: usize,
    pub uploaded_at: Option<i64>,
}

/// Byte offset already shipped for a tailed log; a file first seen at offset
/// `len` is never back-filled with history.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogState {
    pub offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileState {
    pub mtime: Option<i64>,
    pub len: u64,
    pub hash: String,
    pub uploaded_hash: Option<String>,
    pub last_status: LastStatus,
    pub uploaded_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LastStatus {
    Uploaded,
    Rejected { status: u16 },
    Failed { error: String },
}

impl LastStatus {
    /// A rejection is the server telling us this exact payload is unacceptable
    /// (bad token, invalid body); replaying it cannot change the answer, so the
    /// file stays parked until its contents change.
    pub fn needs_retry(&self) -> bool {
        matches!(self, LastStatus::Failed { .. })
    }
}

impl State {
    pub fn load(path: &Path) -> Result<Self, StateError> {
        Ok(load_or_set_aside(path)?.unwrap_or_default())
    }

    pub fn save(&self, path: &Path) -> Result<(), StateError> {
        replace(path, self)
    }
}

/// The accepted icon sheets. `upload-icons` runs beside the daemon, so it must
/// never write the daemon's own state file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Icons(pub BTreeMap<String, FileState>);

impl Icons {
    pub fn path(state_path: &Path) -> PathBuf {
        state_path.with_file_name("icons.json")
    }

    pub fn load(state_path: &Path) -> Result<Self, StateError> {
        match load_or_set_aside(&Self::path(state_path))? {
            Some(icons) => Ok(icons),
            None => Ok(Self(
                read::<State>(state_path)
                    .ok()
                    .flatten()
                    .unwrap_or_default()
                    .icons,
            )),
        }
    }

    pub fn save(&self, state_path: &Path) -> Result<(), StateError> {
        replace(&Self::path(state_path), self)
    }
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StateError> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(StateError::Decode),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(StateError::Io(err)),
    }
}

fn load_or_set_aside<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StateError> {
    let err = match read(path) {
        Err(StateError::Decode(err)) => err,
        other => return other,
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let mut aside = path.as_os_str().to_owned();
    aside.push(format!(".corrupt.{now}"));
    std::fs::rename(path, &aside).map_err(StateError::Io)?;
    tracing::error!(
        path = %path.display(),
        aside = %Path::new(&aside).display(),
        %err,
        "the file is unreadable: set aside, starting from an empty one; files are checked again and logs are followed from their current end"
    );
    Ok(None)
}

/// Written beside the target under a name no other process uses, and flushed
/// to disk before it takes the target's place.
fn replace<T: Serialize>(path: &Path, value: &T) -> Result<(), StateError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(StateError::Io)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(StateError::Encode)?;
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let written = std::fs::File::create(&temp)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written.map_err(StateError::Io)
}

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("state io: {0}")]
    Io(#[source] std::io::Error),
    #[error("decoding state: {0}")]
    Decode(#[source] serde_json::Error),
    #[error("encoding state: {0}")]
    Encode(#[source] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> State {
        let mut state = State::default();
        state.files.insert(
            "Dorsk_erudin-Inventory.txt".into(),
            FileState {
                mtime: Some(1_754_390_000),
                len: 128,
                hash: "abc".into(),
                uploaded_hash: Some("abc".into()),
                last_status: LastStatus::Uploaded,
                uploaded_at: Some(1_754_390_001),
            },
        );
        state
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn an_unreadable_state_file_is_set_aside_and_the_start_goes_on() {
        for torn in [&b""[..], b"{\"files\": {", b"\xff\xfe"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("state.json");
            std::fs::write(&path, torn).unwrap();

            assert_eq!(State::load(&path).unwrap(), State::default());
            let left = names(dir.path());
            assert_eq!(left.len(), 1, "{left:?}");
            assert!(left[0].starts_with("state.json.corrupt."), "{left:?}");
            assert_eq!(std::fs::read(dir.path().join(&left[0])).unwrap(), torn);
        }
    }

    #[test]
    fn icons_recorded_in_the_daemon_state_are_taken_over_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let entry = serde_json::to_value(&sample().files["Dorsk_erudin-Inventory.txt"]).unwrap();
        std::fs::write(
            &path,
            serde_json::json!({ "icons": { "dragitem1.dds": entry } }).to_string(),
        )
        .unwrap();

        State::load(&path).unwrap().save(&path).unwrap();
        let mut icons = Icons::load(&path).unwrap();
        assert_eq!(icons.0.len(), 1, "a daemon save in between loses nothing");

        icons.0.clear();
        icons.save(&path).unwrap();
        assert!(
            Icons::load(&path).unwrap().0.is_empty(),
            "their own file wins once it exists"
        );
    }

    #[test]
    fn round_trips_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("state.json");
        let state = sample();
        state.save(&path).unwrap();
        assert_eq!(State::load(&path).unwrap(), state);
        assert_eq!(
            names(path.parent().unwrap()),
            ["state.json"],
            "no temporary file is left"
        );
    }

    #[test]
    fn overwrites_an_existing_state_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        sample().save(&path).unwrap();

        let mut updated = sample();
        updated
            .files
            .get_mut("Dorsk_erudin-Inventory.txt")
            .unwrap()
            .hash = "def".into();
        updated.save(&path).unwrap();
        assert_eq!(State::load(&path).unwrap(), updated);
    }

    #[test]
    fn log_offsets_round_trip_and_predate_state_files_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut state = sample();
        state
            .logs
            .insert("eqlog_Dorsk_erudin.txt".into(), LogState { offset: 4096 });
        state.save(&path).unwrap();
        assert_eq!(State::load(&path).unwrap(), state);

        std::fs::write(&path, r#"{"files":{}}"#).unwrap();
        assert!(State::load(&path).unwrap().logs.is_empty());
    }

    #[test]
    fn fight_watermarks_round_trip_and_predate_state_files_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut state = sample();
        state.fights.insert(
            "eqlog_Dorsk_erudin.txt".into(),
            FightsState {
                last_start_wall_ms: 1_785_931_338_000,
                uploaded: 13,
                uploaded_at: Some(1_785_931_400),
            },
        );
        state.save(&path).unwrap();
        assert_eq!(State::load(&path).unwrap(), state);

        std::fs::write(&path, r#"{"files":{}}"#).unwrap();
        assert!(State::load(&path).unwrap().fights.is_empty());
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            State::load(&dir.path().join("absent.json")).unwrap(),
            State::default()
        );
    }

    #[test]
    fn only_transport_failures_ask_for_a_retry() {
        assert!(LastStatus::Failed {
            error: "connection refused".into()
        }
        .needs_retry());
        assert!(!LastStatus::Rejected { status: 401 }.needs_retry());
        assert!(!LastStatus::Uploaded.needs_retry());
    }
}
