#![cfg(target_os = "linux")]

mod support;

use eql_core::clock::FakeClock;
use eqld::{config::Config, daemon::Daemon};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use support::{copy_program, fake_game, Started};
use tempfile::TempDir;

fn config(root: &Path, tools: &Path, overlays: &str, enabled: bool) -> Config {
    tuned(root, tools, overlays, enabled, "")
}

fn tuned(root: &Path, tools: &Path, overlays: &str, enabled: bool, extra: &str) -> Config {
    toml::from_str(&text(root, tools, overlays, enabled, extra)).unwrap()
}

fn text(root: &Path, tools: &Path, overlays: &str, enabled: bool, extra: &str) -> String {
    format!(
        r#"
        [game]
        root = "{root}"
        process = "{process}"
        [api]
        url = "http://127.0.0.1:1"
        token = "t"
        [state]
        path = "{state}"
        [tools.log_reader]
        enabled = {enabled}
        exe = "{exe}"
        overlays = [{overlays}]
        {extra}
        "#,
        root = root.display(),
        process = game_name(root),
        state = root.join("state.json").display(),
        exe = tools.join("eql_atlas").display(),
    )
}

fn install(dir: &TempDir, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.path().join(name);
    let staged = dir.path().join(format!("{name}.staged"));
    std::fs::write(&staged, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).unwrap();
    copy_program(&staged, &path);
    path
}

fn game_log(root: &TempDir) -> PathBuf {
    let logs = root.path().join("Logs");
    std::fs::create_dir_all(&logs).unwrap();
    let log = logs.join("eqlog_Dorsk_erudin.txt");
    std::fs::write(&log, "").unwrap();
    log
}

/// The game is looked up machine-wide, so every test has its own name for it,
/// within the 15 characters the kernel keeps.
fn game_name(root: &Path) -> String {
    let unique = root.file_name().unwrap().to_str().unwrap();
    format!("eqg-{}.exe", &unique[unique.len() - 6..])
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[tokio::test]
async fn overlays_follow_the_game_from_launch_to_exit() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    let log = game_log(&root);
    let mut meter = Started::new(tools.path(), "meter");
    install(&tools, "eql_atlas", "exit 0");
    install(
        &tools,
        "eql_dps_meter",
        &format!(
            "printf '%s\\n%s\\n' \"$1\" $$ > {}\nexec sleep 120",
            meter.path()
        ),
    );

    let mut daemon = Daemon::new(config(root.path(), tools.path(), "\"dps\"", false)).unwrap();
    assert_eq!(daemon.overlays(), vec!["dps"]);

    daemon.tick().await;
    assert_eq!(
        daemon.running_overlays(),
        0,
        "no overlay starts while the game is not running"
    );

    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;

    assert_eq!(
        meter.line().await,
        log.display().to_string(),
        "the overlay is pointed at the active character's log"
    );
    let pid = meter.pid().await;
    assert!(alive(pid));

    game.quit();
    daemon.tick().await;
    assert!(!alive(pid), "the overlay is stopped once the game exits");
}

#[tokio::test]
async fn shutdown_takes_the_overlays_with_it() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let mut overlay = Started::new(tools.path(), "overlay");
    install(&tools, "eql_atlas", "exit 0");
    install(
        &tools,
        "eql_friend_overlay",
        &format!("echo $$ > {}\nexec sleep 120", overlay.path()),
    );

    let mut daemon = Daemon::new(config(root.path(), tools.path(), "\"friend\"", false)).unwrap();
    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;

    let pid = overlay.pid().await;
    assert!(alive(pid));

    daemon.shutdown().await;
    assert!(!alive(pid));

    game.quit();
}

#[tokio::test]
async fn the_atlas_overlay_never_starts_beside_the_replay_harvest() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    install(&tools, "eql_atlas", "exit 0");

    let refused = Daemon::new(config(root.path(), tools.path(), "\"atlas\"", true)).unwrap();
    assert!(
        refused.overlays().is_empty(),
        "the atlas autosave would fight --replay"
    );

    let allowed = Daemon::new(config(root.path(), tools.path(), "\"atlas\"", false)).unwrap();
    assert_eq!(allowed.overlays(), vec!["atlas"]);
}

/// The only way to ever get quest data: the Atlas overlay keeps the database
/// live, so the replay that would fight it is skipped instead of refusing it.
#[tokio::test]
async fn atlas_overlay_mode_runs_the_atlas_and_never_replays() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let mut atlas = Started::new(tools.path(), "atlas");
    install(
        &tools,
        "eql_atlas",
        &format!(
            "echo \"$1\" > {}\n[ \"$1\" = --replay ] && exit 0\nexec sleep 120",
            atlas.path()
        ),
    );

    let mut daemon = Daemon::new(tuned(
        root.path(),
        tools.path(),
        "\"atlas\"",
        true,
        "atlas = \"overlay\"\nreplay_secs = 0",
    ))
    .unwrap();
    assert_eq!(daemon.overlays(), vec!["atlas"]);
    assert!(daemon.hidden_overlays().is_empty());

    daemon.tick().await;
    assert!(
        atlas.is_silent(),
        "the overlay owns the database, nothing replays"
    );

    daemon.shutdown().await;

    let mut replaying = Daemon::new(tuned(
        root.path(),
        tools.path(),
        "\"atlas\"",
        true,
        "replay_secs = 0",
    ))
    .unwrap();
    assert!(replaying.overlays().is_empty());
    replaying.tick().await;
    assert_eq!(atlas.line().await, "--replay", "replay mode still replays");
}

#[tokio::test]
async fn the_replay_waits_for_its_interval_on_the_daemon_clock() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let argv = tools.path().join("argv.txt");
    install(
        &tools,
        "eql_atlas",
        &format!("echo \"$1\" >> {}", argv.display()),
    );
    let replays = || {
        std::fs::read_to_string(&argv)
            .unwrap_or_default()
            .matches("--replay")
            .count()
    };

    let clock = FakeClock::at(std::time::UNIX_EPOCH + Duration::from_secs(1_767_225_600));
    let mut daemon = Daemon::new(tuned(
        root.path(),
        tools.path(),
        "",
        true,
        "replay_secs = 120",
    ))
    .unwrap()
    .with_clock(Arc::new(clock.clone()));

    daemon.tick().await;
    assert_eq!(replays(), 1, "the first tick replays");

    clock.advance(Duration::from_secs(119));
    daemon.tick().await;
    assert_eq!(replays(), 1, "not again before the interval");

    clock.advance(Duration::from_secs(1));
    daemon.tick().await;
    assert_eq!(replays(), 2, "again once the interval has passed");
}

#[tokio::test]
async fn a_hidden_overlay_is_still_supervised() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    let log = game_log(&root);
    let mut meter = Started::new(tools.path(), "meter");
    install(&tools, "eql_atlas", "exit 0");
    install(
        &tools,
        "eql_dps_meter",
        &format!("echo \"$1\" > {}\nexec sleep 120", meter.path()),
    );

    let mut daemon = Daemon::new(tuned(
        root.path(),
        tools.path(),
        "\"dps\"",
        false,
        "hidden = [\"dps\"]",
    ))
    .unwrap();
    assert_eq!(daemon.hidden_overlays(), vec!["dps"]);

    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;
    assert_eq!(meter.line().await, log.display().to_string());

    daemon.shutdown().await;
    game.quit();
}

#[tokio::test]
async fn a_hidden_meter_runs_the_headless_tool_when_the_patched_build_is_installed() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    let log = game_log(&root);
    let gui = Started::new(tools.path(), "gui");
    let mut headless = Started::new(tools.path(), "headless");
    install(&tools, "eql_atlas", "exit 0");
    install(
        &tools,
        "eql_dps_meter",
        &format!("echo \"$1\" > {}\nexec sleep 120", gui.path()),
    );
    install(
        &tools,
        "eql_headless",
        &format!("echo \"$1\" > {}\nexec sleep 120", headless.path()),
    );

    let mut daemon = Daemon::new(tuned(
        root.path(),
        tools.path(),
        "\"dps\"",
        false,
        "hidden = [\"dps\"]",
    ))
    .unwrap();
    assert_eq!(daemon.hidden_overlays(), vec!["dps"]);
    assert_eq!(daemon.headless_overlays(), vec!["dps"]);

    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;

    assert_eq!(
        headless.line().await,
        log.display().to_string(),
        "the headless tool got the log, and it takes it exactly as the meter does"
    );
    assert_eq!(daemon.running_overlays(), 1);

    daemon.shutdown().await;
    assert!(gui.is_silent(), "no window was ever started");
    game.quit();
}

#[tokio::test]
async fn a_hidden_name_that_is_not_an_overlay_is_refused_not_launched() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    install(&tools, "eql_atlas", "exit 0");
    install(&tools, "eql_dps_meter", "exec sleep 120");

    let daemon = Daemon::new(tuned(
        root.path(),
        tools.path(),
        "\"dps\"",
        false,
        "hidden = [\"friend\"]",
    ))
    .unwrap();
    assert_eq!(daemon.overlays(), vec!["dps"]);
    assert!(daemon.hidden_overlays().is_empty());
}

#[tokio::test]
async fn overlays_are_toggled_by_editing_the_config_while_the_daemon_runs() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let mut dps_started = Started::new(tools.path(), "dps");
    let mut friend_started = Started::new(tools.path(), "friend");
    install(&tools, "eql_atlas", "exit 0");
    install(
        &tools,
        "eql_dps_meter",
        &format!("echo $$ > {}\nexec sleep 120", dps_started.path()),
    );
    install(
        &tools,
        "eql_friend_overlay",
        &format!("echo $$ > {}\nexec sleep 120", friend_started.path()),
    );

    let config = root.path().join("eqld.toml");
    let write = |overlays: &str| {
        std::fs::write(
            &config,
            text(root.path(), tools.path(), overlays, false, ""),
        )
        .unwrap()
    };
    write("\"dps\"");

    let mut daemon = Daemon::new(Config::load(&config).unwrap())
        .unwrap()
        .watching(config.clone());
    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;
    let dps = dps_started.pid().await;
    assert!(alive(dps));
    assert_eq!(daemon.running_overlays(), 1);

    write("\"dps\", \"friend\"");
    daemon.tick().await;
    assert_eq!(daemon.overlays(), vec!["dps", "friend"]);
    assert!(alive(dps), "the running overlay is not restarted");
    assert_eq!(daemon.running_overlays(), 2);
    let friend = friend_started.pid().await;
    assert!(alive(friend));

    write("\"friend\"");
    daemon.tick().await;
    assert_eq!(daemon.overlays(), vec!["friend"]);
    assert!(!alive(dps), "the de-listed overlay is stopped");
    assert!(alive(friend), "the kept one is untouched");
    assert_eq!(daemon.running_overlays(), 1);

    write("");
    daemon.tick().await;
    assert!(daemon.overlays().is_empty());
    assert!(!alive(friend));

    daemon.shutdown().await;
    game.quit();
}

#[tokio::test]
async fn a_headless_daemon_launches_no_overlay_even_when_an_edit_asks_for_one() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let launched = Started::new(tools.path(), "launched");
    install(&tools, "eql_atlas", "exit 0");
    for name in ["eql_dps_meter", "eql_friend_overlay", "eql_session_report"] {
        install(
            &tools,
            name,
            &format!("echo {name} > {}\nexec sleep 120", launched.path()),
        );
    }

    let config = root.path().join("eqld.toml");
    let write = |overlays: &str| {
        std::fs::write(
            &config,
            text(root.path(), tools.path(), overlays, false, ""),
        )
        .unwrap()
    };
    write("\"dps\"");

    let mut daemon = Daemon::new(Config::load(&config).unwrap().headless())
        .unwrap()
        .watching(config.clone());
    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;
    assert!(daemon.overlays().is_empty());

    write("\"dps\", \"friend\", \"session_report\"");
    daemon.tick().await;
    assert!(daemon.overlays().is_empty());
    assert!(daemon.config().headless);
    assert_eq!(daemon.running_overlays(), 0);

    daemon.shutdown().await;
    assert!(launched.is_silent());
    game.quit();
}

#[tokio::test]
async fn a_broken_config_edit_leaves_the_daemon_on_the_last_good_one() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let mut meter = Started::new(tools.path(), "meter");
    install(&tools, "eql_atlas", "exit 0");
    install(
        &tools,
        "eql_dps_meter",
        &format!("echo $$ > {}\nexec sleep 120", meter.path()),
    );

    let config = root.path().join("eqld.toml");
    std::fs::write(
        &config,
        text(root.path(), tools.path(), "\"dps\"", false, ""),
    )
    .unwrap();

    let mut daemon = Daemon::new(Config::load(&config).unwrap())
        .unwrap()
        .watching(config.clone());
    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;
    let pid = meter.pid().await;
    assert!(alive(pid));

    std::fs::write(&config, "[tools.log_reader\noverlays = [").unwrap();
    daemon.tick().await;
    assert_eq!(daemon.overlays(), vec!["dps"]);
    assert!(alive(pid), "a config that will not parse changes nothing");

    daemon.shutdown().await;
    game.quit();
}

#[tokio::test]
async fn an_edit_to_a_restart_only_field_keeps_the_running_value() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    install(&tools, "eql_atlas", "exit 0");
    install(&tools, "eql_dps_meter", "exec sleep 120");

    let config = root.path().join("eqld.toml");
    std::fs::write(
        &config,
        text(root.path(), tools.path(), "\"dps\"", false, ""),
    )
    .unwrap();
    let mut daemon = Daemon::new(Config::load(&config).unwrap())
        .unwrap()
        .watching(config.clone());

    let moved = TempDir::new().unwrap();
    std::fs::write(
        &config,
        text(moved.path(), tools.path(), "\"dps\"", false, "")
            .replace("token = \"t\"", "token = \"rotated\""),
    )
    .unwrap();
    daemon.tick().await;

    assert_eq!(daemon.config().game.root, root.path());
    assert_eq!(daemon.config().api.token, "t");
    assert_eq!(daemon.overlays(), vec!["dps"]);
}

#[tokio::test]
async fn switching_the_atlas_mode_swaps_the_replay_tick_for_the_overlay() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    let mut atlas = Started::new(tools.path(), "atlas");
    install(
        &tools,
        "eql_atlas",
        &format!(
            "echo \"$1\" > {}\n[ \"$1\" = --replay ] && exit 0\nexec sleep 120",
            atlas.path()
        ),
    );

    let config = root.path().join("eqld.toml");
    let write = |mode: &str| {
        std::fs::write(
            &config,
            text(
                root.path(),
                tools.path(),
                "\"atlas\"",
                true,
                &format!("replay_secs = 0\n{mode}"),
            ),
        )
        .unwrap()
    };
    write("");

    let mut daemon = Daemon::new(Config::load(&config).unwrap())
        .unwrap()
        .watching(config.clone());
    assert!(
        daemon.overlays().is_empty(),
        "the atlas overlay is refused while the replay tick owns the database"
    );
    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;
    assert_eq!(atlas.line().await, "--replay");

    write("atlas = \"overlay\"");
    daemon.tick().await;
    assert_eq!(daemon.overlays(), vec!["atlas"]);
    let seen = atlas.line().await;
    assert!(
        seen.contains("eqlog_Dorsk_erudin"),
        "the overlay started: {seen:?}"
    );
    assert!(atlas.is_silent(), "the replay tick stopped");

    write("");
    daemon.tick().await;
    assert!(
        daemon.overlays().is_empty(),
        "the atlas overlay is refused again"
    );
    assert_eq!(
        atlas.line().await,
        "--replay",
        "and the replay tick is back"
    );

    daemon.shutdown().await;
    game.quit();
}

#[tokio::test]
async fn an_uninstalled_overlay_is_skipped_without_killing_the_daemon() {
    let root = TempDir::new().unwrap();
    let tools = TempDir::new().unwrap();
    game_log(&root);
    install(&tools, "eql_atlas", "exit 0");

    let mut daemon = Daemon::new(config(
        root.path(),
        tools.path(),
        "\"dps\", \"friend\"",
        false,
    ))
    .unwrap();
    assert!(daemon.overlays().is_empty());

    let mut game = fake_game(tools.path(), &game_name(root.path()));
    daemon.tick().await;
    game.quit();
}
