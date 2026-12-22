use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub game: GameConfig,
    pub api: ApiConfig,
    #[serde(default)]
    pub state: StateConfig,
    #[serde(default)]
    pub harvest: HarvestConfig,
    #[serde(default)]
    pub tools: ToolsConfig,
    #[serde(default)]
    pub socials: SocialsConfig,
    #[serde(default)]
    pub skin: SkinConfig,
    #[serde(default)]
    pub log: LogConfig,
    #[serde(skip)]
    pub headless: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogConfig {
    pub colour: Option<bool>,
    pub color: Option<bool>,
    #[serde(default = "default_log_upload")]
    pub upload: bool,
    pub device: Option<String>,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            colour: None,
            color: None,
            upload: default_log_upload(),
            device: None,
        }
    }
}

fn default_log_upload() -> bool {
    true
}

impl LogConfig {
    pub fn device(&self) -> String {
        self.device
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(crate::diag::host_name)
    }

    /// Unset follows NO_COLOR, which a console that cannot render the escape
    /// codes has no way to tell us about.
    pub fn colour(&self) -> bool {
        self.colour
            .or(self.color)
            .unwrap_or_else(|| std::env::var_os("NO_COLOR").is_none())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SocialsConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_socials_bar")]
    pub bar: u32,
    #[serde(default = "default_socials_page")]
    pub page: u32,
}

impl Default for SocialsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bar: default_socials_bar(),
            page: default_socials_page(),
        }
    }
}

impl SocialsConfig {
    pub fn placement(&self) -> crate::socials::Placement {
        crate::socials::Placement {
            bar: self.bar,
            page: self.page,
        }
    }
}

fn default_socials_bar() -> u32 {
    1
}

fn default_socials_page() -> u32 {
    1
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SkinConfig {
    #[serde(default)]
    pub enabled: bool,
    pub layout: Option<String>,
    pub name: Option<String>,
    #[serde(default = "default_skin_check_secs")]
    pub check_secs: u64,
    #[serde(default)]
    pub export: bool,
    pub channel: Option<String>,
    pub screen: Option<(i32, i32)>,
}

impl SkinConfig {
    pub fn channel(&self) -> Option<&str> {
        self.enabled
            .then_some(self.channel.as_deref())
            .flatten()
            .map(str::trim)
            .filter(|channel| !channel.is_empty())
    }

    pub fn wanted(&self) -> Option<&str> {
        self.enabled.then_some(self.layout.as_deref()).flatten()
    }

    /// `0` asks for a check on every poll tick; anything else is held to 30s so
    /// a small `poll_secs` cannot turn into a bundle download per second.
    pub fn check_interval(&self) -> std::time::Duration {
        match self.check_secs {
            0 => std::time::Duration::ZERO,
            secs => std::time::Duration::from_secs(secs.max(30)),
        }
    }
}

fn default_skin_check_secs() -> u64 {
    300
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ToolsConfig {
    #[serde(default)]
    pub log_reader: LogReaderConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogReaderConfig {
    #[serde(default)]
    pub enabled: bool,
    pub exe: Option<PathBuf>,
    pub repo: Option<String>,
    pub version: Option<String>,
    /// SHA-256 of the package to install, for a `repo` or `version` other than ours.
    pub sha256: Option<String>,
    /// Unlike the social and the skin, the installer writes only into its own
    /// directory and never the game root, so it does not wait for the client.
    #[serde(default = "default_auto_install")]
    pub auto_install: bool,
    #[serde(default = "default_replay_secs")]
    pub replay_secs: u64,
    #[serde(default = "default_replay_timeout_secs")]
    pub replay_timeout_secs: u64,
    #[serde(default)]
    pub overlays: Vec<String>,
    /// A subset of `overlays` that runs without a window: the headless build
    /// where one exists, an isolated Windows desktop otherwise.
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default)]
    pub atlas: AtlasMode,
}

/// Who keeps the Atlas database: the headless `--replay` tick, or a live Atlas
/// overlay. Only the overlay tracks quests, and only if a human curates them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AtlasMode {
    #[default]
    Replay,
    Overlay,
}

impl LogReaderConfig {
    pub fn replay_enabled(&self) -> bool {
        self.enabled && self.atlas == AtlasMode::Replay
    }

    pub fn repo(&self) -> &str {
        self.repo.as_deref().unwrap_or(crate::tools::DEFAULT_REPO)
    }

    pub fn version(&self) -> &str {
        self.version
            .as_deref()
            .unwrap_or(crate::tools::DEFAULT_VERSION)
    }

    pub fn replay_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.replay_secs.max(10))
    }

    pub fn replay_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.replay_timeout_secs.max(10))
    }
}

impl Default for LogReaderConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            exe: None,
            repo: None,
            version: None,
            sha256: None,
            auto_install: default_auto_install(),
            replay_secs: default_replay_secs(),
            replay_timeout_secs: default_replay_timeout_secs(),
            overlays: Vec::new(),
            hidden: Vec::new(),
            atlas: AtlasMode::default(),
        }
    }
}

fn default_auto_install() -> bool {
    true
}

fn default_replay_secs() -> u64 {
    120
}

fn default_replay_timeout_secs() -> u64 {
    600
}

#[derive(Debug, Clone, Deserialize)]
pub struct GameConfig {
    /// Same tree on Windows and inside the osxEQL Wine prefix.
    pub root: PathBuf,
    #[serde(default = "default_poll_secs")]
    pub poll_secs: u64,
    #[serde(default = "default_game_process")]
    pub process: String,
}

fn default_game_process() -> String {
    crate::overlays::GAME_PROCESS.to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiConfig {
    pub url: String,
    #[serde(default)]
    pub token: String,
    /// The environment variable holding the token, so the file can stay free of it.
    pub token_env: Option<String>,
}

impl ApiConfig {
    fn resolve(&mut self, env: impl Fn(&str) -> Option<String>) -> Result<(), String> {
        let named = self
            .token_env
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty());
        match (named, self.token.trim().is_empty()) {
            (Some(_), false) => Err("set api.token or api.token_env, not both".into()),
            (None, true) => Err("api.token or api.token_env is required".into()),
            (None, false) => Ok(()),
            (Some(name), true) => {
                let value = env(name)
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty());
                self.token = value.ok_or_else(|| {
                    format!("api.token_env names {name}, which is unset or empty")
                })?;
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StateConfig {
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct HarvestConfig {
    #[serde(default)]
    pub enabled: bool,
    pub dir: Option<PathBuf>,
}

fn default_poll_secs() -> u64 {
    5
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path)
            .map_err(|source| ConfigError::Read(path.to_path_buf(), source))?;
        Self::parse(path, &text, |name| std::env::var(name).ok())
    }

    fn parse(
        path: &Path,
        text: &str,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let mut config: Config = toml::from_str(text)
            .map_err(|source| ConfigError::Parse(path.to_path_buf(), source))?;
        config
            .api
            .resolve(env)
            .map_err(|why| ConfigError::Token(path.to_path_buf(), why))?;
        Ok(config)
    }

    /// Never opens a window and never writes into the game root, whatever the
    /// file asks for now or after an edit: for a daemon sharing the bot's desktop.
    pub fn headless(mut self) -> Self {
        self.headless = true;
        let reader = &mut self.tools.log_reader;
        reader.overlays.clear();
        reader.hidden.clear();
        reader.atlas = AtlasMode::Replay;
        self.socials.enabled = false;
        self.skin.enabled = false;
        self.skin.export = false;
        self
    }

    pub fn poll_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.game.poll_secs.max(1))
    }

    pub fn state_path(&self) -> PathBuf {
        self.state.path.clone().unwrap_or_else(default_state_path)
    }

    /// `None` when the client cannot be seen in the process list at all, and
    /// eqld must therefore never conclude that the game is closed.
    pub fn game_process(&self) -> Option<&str> {
        let name = self.game.process.trim();
        (!name.is_empty() && !name.eq_ignore_ascii_case("none")).then_some(name)
    }

    pub fn endpoint(&self) -> String {
        self.api_url("inventory")
    }

    pub fn events_endpoint(&self) -> String {
        self.api_url("events")
    }

    pub fn harvest_endpoint(&self) -> String {
        self.api_url("harvest")
    }

    pub fn fights_endpoint(&self) -> String {
        self.api_url("fights")
    }

    pub fn device_logs_endpoint(&self) -> String {
        self.api_url("device-logs")
    }

    /// Ours, beside the state file: the log reader's own directory is scanned
    /// and shipped wholesale, and fights do not travel that way.
    pub fn fights_dir(&self) -> PathBuf {
        self.state_path()
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(|parent| parent.join("fights"))
            .unwrap_or_else(|| PathBuf::from("fights"))
    }

    pub fn icon_sheet_endpoint(&self, sheet: u32) -> String {
        self.api_url(&format!("icons/sheets/{sheet}"))
    }

    pub fn harvest_dir(&self) -> Option<PathBuf> {
        if !self.harvest.enabled && !self.tools.log_reader.enabled {
            return None;
        }
        self.harvest
            .dir
            .clone()
            .or_else(crate::harvest::default_dir)
    }

    fn api_url(&self, path: &str) -> String {
        format!("{}/api/v1/{path}", self.api.url.trim_end_matches('/'))
    }

    /// Fields a running daemon cannot swap under itself: the state file it
    /// holds open, the tree it walks, and the endpoint its client posts to.
    pub fn frozen_changes(&self, next: &Config) -> Vec<&'static str> {
        let mut frozen = Vec::new();
        if self.game.root != next.game.root {
            frozen.push("game.root");
        }
        if self.game.poll_secs != next.game.poll_secs {
            frozen.push("game.poll_secs");
        }
        if self.api.url != next.api.url {
            frozen.push("api.url");
        }
        if self.api.token != next.api.token {
            frozen.push("api.token");
        }
        if self.state.path != next.state.path {
            frozen.push("state.path");
        }
        if self.log.colour() != next.log.colour() {
            frozen.push("log.colour");
        }
        frozen
    }

    /// Keeps every frozen field of `self`, takes the rest from `next`.
    pub fn hot_swap(&self, next: Config) -> Config {
        let swapped = Config {
            game: GameConfig {
                root: self.game.root.clone(),
                poll_secs: self.game.poll_secs,
                process: next.game.process,
            },
            api: self.api.clone(),
            state: self.state.clone(),
            harvest: next.harvest,
            tools: next.tools,
            socials: next.socials,
            skin: next.skin,
            log: LogConfig {
                colour: self.log.colour,
                color: self.log.color,
                upload: next.log.upload,
                device: next.log.device,
            },
            headless: false,
        };
        if self.headless {
            swapped.headless()
        } else {
            swapped
        }
    }
}

/// Polls one config file for edits. A file that cannot be read or parsed is
/// reported once and then stays quiet until its bytes change again, so the
/// daemon keeps running on the last config that worked.
pub struct Watch {
    path: PathBuf,
    seen: Option<String>,
}

impl Watch {
    pub fn new(path: PathBuf) -> Self {
        let seen = std::fs::read(&path)
            .ok()
            .map(|bytes| crate::daemon::bytes_hash(&bytes));
        Self { path, seen }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `None` while the file is byte-identical to the last one reported.
    pub fn poll(&mut self) -> Option<Result<Config, ConfigError>> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(source) => {
                let first = self.seen.take();
                return first.map(|_| Err(ConfigError::Read(self.path.clone(), source)));
            }
        };
        let digest = crate::daemon::bytes_hash(&bytes);
        if self.seen.as_deref() == Some(digest.as_str()) {
            return None;
        }
        self.seen = Some(digest);
        let text = match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(err) => {
                return Some(Err(ConfigError::Read(
                    self.path.clone(),
                    std::io::Error::new(std::io::ErrorKind::InvalidData, err),
                )));
            }
        };
        Some(Config::parse(&self.path, &text, |name| {
            std::env::var(name).ok()
        }))
    }
}

pub fn default_state_path() -> PathBuf {
    dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .map(|dir| dir.join("eqld").join("state.json"))
        .unwrap_or_else(|| PathBuf::from("eqld-state.json"))
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("reading {0}: {1}")]
    Read(PathBuf, #[source] std::io::Error),
    #[error("parsing {0}: {1}")]
    Parse(PathBuf, #[source] toml::de::Error),
    #[error("{0}: {1}")]
    Token(PathBuf, String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_colour_is_on_unless_the_config_turns_it_off() {
        let with = |section: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                {section}
                "#
            ))
            .unwrap()
        };
        assert!(with("").log.colour(), "absent section keeps colour");
        assert!(!with("[log]\ncolour = false").log.colour());
        assert!(with("[log]\ncolour = true").log.colour());
        assert!(
            !with("[log]\ncolor = false").log.colour(),
            "either spelling"
        );
    }

    #[test]
    fn changing_log_colour_asks_for_a_restart() {
        let base: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        let mut quiet = base.clone();
        quiet.log.colour = Some(false);
        assert!(base.frozen_changes(&quiet).contains(&"log.colour"));
        assert!(
            base.hot_swap(quiet).log.colour(),
            "the running value is kept until a restart"
        );
    }

    #[test]
    fn log_uploading_is_switched_on_and_off_while_the_daemon_runs() {
        let base: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        assert!(base.log.upload, "uploading is on unless it is turned off");
        assert_eq!(base.log.device(), crate::diag::host_name());

        let mut next = base.clone();
        next.log.upload = false;
        next.log.device = Some("phone".into());
        assert!(
            base.frozen_changes(&next).is_empty(),
            "neither needs a restart"
        );

        let merged = base.hot_swap(next);
        assert!(!merged.log.upload);
        assert_eq!(merged.log.device(), "phone");
    }

    #[test]
    fn a_blank_device_falls_back_to_the_hostname() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [log]
            device = "  "
            "#,
        )
        .unwrap();
        assert_eq!(config.log.device(), crate::diag::host_name());
    }

    #[test]
    fn applies_defaults() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "https://eql.example.com"
            token = "secret"
            "#,
        )
        .unwrap();
        assert_eq!(config.game.poll_secs, 5);
        assert_eq!(config.poll_interval().as_secs(), 5);
        assert!(config.state.path.is_none());
        assert!(!config.harvest.enabled);
        assert_eq!(config.harvest_dir(), None);
        assert_eq!(config.state_path(), default_state_path());
    }

    #[test]
    fn reads_explicit_values() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "C:\\EQ"
            poll_secs = 30
            [api]
            url = "http://localhost:8080/"
            token = "t"
            [state]
            path = "state.json"
            "#,
        )
        .unwrap();
        assert_eq!(config.game.poll_secs, 30);
        assert_eq!(config.state_path(), PathBuf::from("state.json"));
        assert_eq!(config.endpoint(), "http://localhost:8080/api/v1/inventory");
        assert_eq!(
            config.events_endpoint(),
            "http://localhost:8080/api/v1/events"
        );
        assert_eq!(
            config.harvest_endpoint(),
            "http://localhost:8080/api/v1/harvest"
        );
        assert_eq!(
            config.icon_sheet_endpoint(379),
            "http://localhost:8080/api/v1/icons/sheets/379"
        );
        assert_eq!(
            config.fights_endpoint(),
            "http://localhost:8080/api/v1/fights"
        );
        assert_eq!(config.fights_dir(), PathBuf::from("fights"));
    }

    #[test]
    fn fights_are_staged_beside_the_state_file() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [state]
            path = "/var/lib/eqld/state.json"
            "#,
        )
        .unwrap();
        assert_eq!(
            config.fights_dir(),
            PathBuf::from("/var/lib/eqld/fights"),
            "never the log reader's directory, which is uploaded wholesale"
        );
    }

    #[test]
    fn harvest_stays_off_until_it_is_switched_on() {
        let with = |harvest: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                {harvest}
                "#
            ))
            .unwrap()
        };
        assert_eq!(with("[harvest]\nenabled = false").harvest_dir(), None);
        assert_eq!(
            with("[harvest]\nenabled = true\ndir = \"/tmp/reader\"").harvest_dir(),
            Some(PathBuf::from("/tmp/reader"))
        );
        assert_eq!(
            with("[harvest]\nenabled = true").harvest_dir(),
            crate::harvest::default_dir()
        );
        assert_eq!(with("[harvest]\ndir = \"/tmp/reader\"").harvest_dir(), None);
    }

    #[test]
    fn enabling_the_log_reader_switches_harvest_on_without_a_harvest_section() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            enabled = true
            "#,
        )
        .unwrap();
        assert!(config.tools.log_reader.enabled);
        assert_eq!(config.harvest_dir(), crate::harvest::default_dir());
        assert_eq!(config.tools.log_reader.repo(), crate::tools::DEFAULT_REPO);
        assert_eq!(
            config.tools.log_reader.version(),
            crate::tools::DEFAULT_VERSION
        );
        assert_eq!(config.tools.log_reader.replay_interval().as_secs(), 120);
        assert_eq!(config.tools.log_reader.replay_timeout().as_secs(), 600);
    }

    #[test]
    fn log_reader_overrides_are_read_and_clamped() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            enabled = true
            exe = "/opt/eql/eql_atlas.exe"
            repo = "blastlaster/eql-log-reader"
            version = "v2.0"
            replay_secs = 0
            replay_timeout_secs = 1
            "#,
        )
        .unwrap();
        assert_eq!(
            config.tools.log_reader.exe,
            Some(PathBuf::from("/opt/eql/eql_atlas.exe"))
        );
        assert_eq!(
            config.tools.log_reader.repo(),
            "blastlaster/eql-log-reader",
            "a rig can still be pointed back at stock upstream"
        );
        assert_eq!(config.tools.log_reader.version(), "v2.0");
        assert_eq!(config.tools.log_reader.replay_interval().as_secs(), 10);
        assert_eq!(config.tools.log_reader.replay_timeout().as_secs(), 10);
    }

    #[test]
    fn the_log_reader_stays_off_by_default() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        assert!(!config.tools.log_reader.enabled);
        assert_eq!(config.harvest_dir(), None);
    }

    #[test]
    fn no_overlays_are_configured_by_default() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            enabled = true
            "#,
        )
        .unwrap();
        assert!(config.tools.log_reader.overlays.is_empty());
    }

    #[test]
    fn overlays_are_read_in_the_order_they_are_listed() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            enabled = true
            overlays = ["dps", "session_report"]
            "#,
        )
        .unwrap();
        assert_eq!(config.tools.log_reader.overlays, ["dps", "session_report"]);
        assert_eq!(
            crate::overlays::plan(&config.tools.log_reader).wanted,
            vec![
                crate::overlays::Overlay::Dps,
                crate::overlays::Overlay::SessionReport
            ]
        );
    }

    #[test]
    fn the_atlas_is_kept_by_replay_unless_the_overlay_is_asked_for() {
        let with = |mode: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                [tools.log_reader]
                enabled = true
                overlays = ["atlas"]
                {mode}
                "#
            ))
            .unwrap()
        };
        let default = with("");
        assert_eq!(default.tools.log_reader.atlas, AtlasMode::Replay);
        assert!(default.tools.log_reader.replay_enabled());

        let overlay = with(r#"atlas = "overlay""#);
        assert_eq!(overlay.tools.log_reader.atlas, AtlasMode::Overlay);
        assert!(!overlay.tools.log_reader.replay_enabled());
        assert!(
            overlay.harvest_dir().is_some(),
            "the files are still shipped"
        );
    }

    #[test]
    fn hidden_overlays_are_read_and_default_to_none() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            enabled = true
            overlays = ["dps"]
            hidden = ["dps"]
            "#,
        )
        .unwrap();
        assert_eq!(config.tools.log_reader.hidden, ["dps"]);
        assert_eq!(
            crate::overlays::plan(&config.tools.log_reader).hidden,
            vec![crate::overlays::Overlay::Dps]
        );

        let bare: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            enabled = true
            "#,
        )
        .unwrap();
        assert!(bare.tools.log_reader.hidden.is_empty());
    }

    #[test]
    fn overlays_alone_do_not_switch_the_replay_harvest_on() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [tools.log_reader]
            overlays = ["dps"]
            "#,
        )
        .unwrap();
        assert!(!config.tools.log_reader.enabled);
        assert_eq!(config.harvest_dir(), None);
    }

    fn write(path: &Path, overlays: &str) {
        std::fs::write(
            path,
            format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                [tools.log_reader]
                enabled = true
                overlays = [{overlays}]
                "#
            ),
        )
        .unwrap();
    }

    #[test]
    fn a_config_that_has_not_changed_is_not_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eqld.toml");
        write(&path, "\"dps\"");
        let mut watch = Watch::new(path.clone());
        assert!(watch.poll().is_none());

        write(&path, "\"dps\"");
        assert!(watch.poll().is_none(), "identical bytes are not a change");

        write(&path, "\"dps\", \"friend\"");
        let reloaded = watch.poll().unwrap().unwrap();
        assert_eq!(reloaded.tools.log_reader.overlays, ["dps", "friend"]);
        assert!(watch.poll().is_none(), "the change is reported once");
    }

    #[test]
    fn a_config_written_after_the_watch_started_is_picked_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eqld.toml");
        let mut watch = Watch::new(path.clone());
        assert_eq!(watch.path(), path);
        assert!(watch.poll().is_none(), "it was never there to begin with");

        write(&path, "\"dps\"");
        assert_eq!(
            watch.poll().unwrap().unwrap().tools.log_reader.overlays,
            ["dps"]
        );
    }

    #[test]
    fn a_malformed_config_is_reported_once_and_then_recovers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eqld.toml");
        write(&path, "\"dps\"");
        let mut watch = Watch::new(path.clone());

        std::fs::write(&path, "overlays = [\"dps\"").unwrap();
        let err = watch.poll().unwrap().unwrap_err();
        assert!(matches!(err, ConfigError::Parse(..)), "{err}");
        assert!(
            watch.poll().is_none(),
            "the same broken file is not reported again"
        );

        write(&path, "\"friend\"");
        assert_eq!(
            watch.poll().unwrap().unwrap().tools.log_reader.overlays,
            ["friend"]
        );
    }

    #[test]
    fn a_config_that_disappears_is_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eqld.toml");
        write(&path, "\"dps\"");
        let mut watch = Watch::new(path.clone());

        std::fs::remove_file(&path).unwrap();
        let err = watch.poll().unwrap().unwrap_err();
        assert!(matches!(err, ConfigError::Read(..)), "{err}");
        assert!(watch.poll().is_none(), "a still-missing file stays quiet");

        write(&path, "\"dps\"");
        assert_eq!(
            watch.poll().unwrap().unwrap().tools.log_reader.overlays,
            ["dps"]
        );
    }

    #[test]
    fn only_the_fields_a_running_daemon_can_swap_are_taken_from_a_reload() {
        let before: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            poll_secs = 5
            [api]
            url = "https://a"
            token = "t"
            [state]
            path = "a.json"
            [tools.log_reader]
            overlays = ["dps"]
            "#,
        )
        .unwrap();
        let after: Config = toml::from_str(
            r#"
            [game]
            root = "/games/other"
            poll_secs = 30
            [api]
            url = "https://b"
            token = "u"
            [state]
            path = "b.json"
            [harvest]
            enabled = true
            [socials]
            enabled = true
            [tools.log_reader]
            enabled = true
            overlays = ["dps", "friend"]
            hidden = ["friend"]
            atlas = "overlay"
            "#,
        )
        .unwrap();

        assert_eq!(
            before.frozen_changes(&after),
            vec![
                "game.root",
                "game.poll_secs",
                "api.url",
                "api.token",
                "state.path"
            ]
        );
        assert!(before.frozen_changes(&before.clone()).is_empty());

        let merged = before.hot_swap(after);
        assert_eq!(merged.game.root, PathBuf::from("/games/eq"));
        assert_eq!(merged.game.poll_secs, 5);
        assert_eq!(merged.api.url, "https://a");
        assert_eq!(merged.api.token, "t");
        assert_eq!(merged.state_path(), PathBuf::from("a.json"));
        assert!(merged.harvest.enabled);
        assert!(merged.tools.log_reader.enabled);
        assert_eq!(merged.tools.log_reader.overlays, ["dps", "friend"]);
        assert_eq!(merged.tools.log_reader.hidden, ["friend"]);
        assert_eq!(merged.tools.log_reader.atlas, AtlasMode::Overlay);
        assert!(merged.socials.enabled);
    }

    #[test]
    fn the_log_reader_installs_itself_unless_that_is_turned_off() {
        let with = |tools: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                {tools}
                "#
            ))
            .unwrap()
        };
        assert!(
            with("[tools.log_reader]\nenabled = true")
                .tools
                .log_reader
                .auto_install,
            "asking for the reader asks for it to be there"
        );
        assert!(
            !with("[tools.log_reader]\nenabled = true\nauto_install = false")
                .tools
                .log_reader
                .auto_install
        );
        assert!(
            with("").tools.log_reader.auto_install,
            "an absent section still carries the default"
        );
        assert!(
            with("")
                .frozen_changes(&with("[tools.log_reader]\nauto_install = false"))
                .is_empty(),
            "it is hot-swappable like the rest of the section"
        );
    }

    #[test]
    fn the_social_button_lands_on_the_first_hotbar_unless_it_is_pointed_elsewhere() {
        let with = |socials: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                {socials}
                "#
            ))
            .unwrap()
        };
        let default = with("[socials]\nenabled = true");
        assert_eq!(default.socials.bar, 1);
        assert_eq!(default.socials.page, 1);
        assert!(default.socials.placement().wanted());

        let elsewhere = with("[socials]\nenabled = true\nbar = 4\npage = 2");
        assert_eq!(
            elsewhere.socials.placement(),
            crate::socials::Placement { bar: 4, page: 2 }
        );

        assert!(
            !with("[socials]\nenabled = true\nbar = 0")
                .socials
                .placement()
                .wanted(),
            "bar 0 asks for the social without a hotbutton"
        );
    }

    #[test]
    fn the_in_game_social_stays_off_until_it_is_asked_for() {
        let bare: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        assert!(!bare.socials.enabled);

        let asked: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            [socials]
            enabled = true
            "#,
        )
        .unwrap();
        assert!(asked.socials.enabled);
        assert!(
            bare.frozen_changes(&asked).is_empty(),
            "it is hot-swappable"
        );
    }

    #[test]
    fn the_game_process_defaults_to_the_windows_client_and_can_be_renamed() {
        let with = |game: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                {game}
                [api]
                url = "u"
                token = "t"
                "#
            ))
            .unwrap()
        };
        assert_eq!(with("").game.process, crate::overlays::GAME_PROCESS);
        assert_eq!(with("").game_process(), Some("eqgame.exe"));
        assert_eq!(
            with(r#"process = "eqgame64.exe""#).game_process(),
            Some("eqgame64.exe")
        );
        for undetectable in [
            r#"process = """#,
            r#"process = "  ""#,
            r#"process = "none""#,
        ] {
            assert_eq!(
                with(undetectable).game_process(),
                None,
                "{undetectable} says the client cannot be seen at all"
            );
        }
    }

    #[test]
    fn the_game_process_is_swapped_without_a_restart() {
        let before: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        let after: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            process = "wine-preloader"
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        assert!(before.frozen_changes(&after).is_empty());
        assert_eq!(
            before.hot_swap(after).game_process(),
            Some("wine-preloader")
        );
    }

    #[test]
    fn the_skin_stays_off_until_a_layout_is_named_and_it_is_switched_on() {
        let with = |skin: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "u"
                token = "t"
                {skin}
                "#
            ))
            .unwrap()
        };
        let bare = with("");
        assert!(!bare.skin.enabled);
        assert_eq!(bare.skin.wanted(), None);

        assert_eq!(
            with("[skin]\nlayout = \"dorskui\"").skin.wanted(),
            None,
            "naming a layout is not asking for it"
        );
        let on = with("[skin]\nenabled = true\nlayout = \"dorskui\"\nname = \"v4\"");
        assert_eq!(on.skin.wanted(), Some("dorskui"));
        assert_eq!(on.skin.name.as_deref(), Some("v4"));
        assert_eq!(on.skin.check_interval().as_secs(), 300);
        assert_eq!(
            with("[skin]\nenabled = true\nlayout = \"a\"\ncheck_secs = 1")
                .skin
                .check_interval()
                .as_secs(),
            30,
            "the bundle is not fetched on every poll tick"
        );
        assert_eq!(
            with("[skin]\nenabled = true\nlayout = \"a\"\ncheck_secs = 0")
                .skin
                .check_interval(),
            std::time::Duration::ZERO,
            "unless zero asks for exactly that"
        );
        assert!(
            bare.frozen_changes(&on).is_empty(),
            "the skin is hot-swappable"
        );
        assert_eq!(bare.hot_swap(on).skin.wanted(), Some("dorskui"));
    }

    #[test]
    fn clamps_zero_poll_to_one_second() {
        let config: Config = toml::from_str(
            r#"
            [game]
            root = "/games/eq"
            poll_secs = 0
            [api]
            url = "u"
            token = "t"
            "#,
        )
        .unwrap();
        assert_eq!(config.poll_interval().as_secs(), 1);
    }

    fn parsed(api: &str, env: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let text =
            format!("[game]\nroot = \"/games/eq\"\n[api]\nurl = \"http://eqls:8080\"\n{api}\n");
        Config::parse(Path::new("eqld.toml"), &text, |name| {
            env.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn the_token_can_come_from_a_named_environment_variable_instead_of_the_file() {
        let from_env = parsed(
            r#"token_env = "EQLS_MACHINE_TOKEN""#,
            &[("EQLS_MACHINE_TOKEN", "s3cret")],
        )
        .unwrap();
        assert_eq!(from_env.api.token, "s3cret");
        assert_eq!(
            parsed(r#"token = "inline""#, &[]).unwrap().api.token,
            "inline"
        );

        for (api, env, says) in [
            (
                r#"token_env = "EQLS_MACHINE_TOKEN""#,
                &[][..],
                "EQLS_MACHINE_TOKEN",
            ),
            (
                r#"token_env = "EQLS_MACHINE_TOKEN""#,
                &[("EQLS_MACHINE_TOKEN", " ")][..],
                "EQLS_MACHINE_TOKEN",
            ),
            (
                "token = \"inline\"\ntoken_env = \"EQLS_MACHINE_TOKEN\"",
                &[("EQLS_MACHINE_TOKEN", "s3cret")][..],
                "not both",
            ),
            ("", &[][..], "api.token"),
        ] {
            let err = parsed(api, env).unwrap_err();
            assert!(matches!(err, ConfigError::Token(..)), "{api}: {err}");
            assert!(err.to_string().contains(says), "{api}: {err}");
            assert!(
                !err.to_string().contains("s3cret"),
                "the token never lands in an error"
            );
        }
    }

    #[test]
    fn a_headless_config_drops_every_overlay_and_game_root_write_even_after_an_edit() {
        let asks_for_everything = |token: &str| -> Config {
            toml::from_str(&format!(
                r#"
                [game]
                root = "/games/eq"
                [api]
                url = "https://a"
                token = "{token}"
                [socials]
                enabled = true
                [skin]
                enabled = true
                export = true
                layout = "dorskui"
                [tools.log_reader]
                enabled = true
                overlays = ["dps", "friend", "session_report", "atlas"]
                hidden = ["dps"]
                atlas = "overlay"
                "#
            ))
            .unwrap()
        };
        let stripped = |config: &Config| {
            let reader = &config.tools.log_reader;
            assert!(config.headless);
            assert!(reader.overlays.is_empty() && reader.hidden.is_empty());
            assert_eq!(reader.atlas, AtlasMode::Replay);
            assert!(
                reader.enabled,
                "the windowless replay and fights tools still run"
            );
            assert!(!config.socials.enabled);
            assert!(!config.skin.enabled && !config.skin.export);
            assert!(crate::overlays::plan(reader).wanted.is_empty());
        };

        let headless = asks_for_everything("t").headless();
        stripped(&headless);
        stripped(&headless.hot_swap(asks_for_everything("u")));

        let windowed = asks_for_everything("t");
        assert!(!windowed.headless);
        assert_eq!(
            windowed
                .hot_swap(asks_for_everything("u"))
                .tools
                .log_reader
                .overlays
                .len(),
            4
        );
    }
}
