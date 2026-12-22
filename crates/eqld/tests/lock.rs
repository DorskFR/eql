//! Nothing in this binary may spawn a process: between fork and exec a child
//! holds a copy of every open lock, and a re-acquire at that moment is refused.

use eqld::lock::{default_path, Holder, Lock, LockError, FILE_NAME};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
};

/// Above every kernel's pid limit, so it names no process.
const DEAD_PID: u32 = i32::MAX as u32;

fn me() -> Holder {
    Holder {
        pid: std::process::id(),
        name: "eqld".into(),
    }
}

#[test]
fn the_lock_sits_beside_the_state_file() {
    assert_eq!(
        default_path(Path::new("/var/lib/eqld/state.json")),
        PathBuf::from("/var/lib/eqld/eqld.lock")
    );
    assert_eq!(
        default_path(Path::new("state.json")),
        PathBuf::from("eqld.lock")
    );
}

#[test]
fn a_second_instance_is_refused_and_told_which_pid_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let held = Lock::acquire(&path, false).unwrap();
    assert!(path.exists());
    assert_eq!(held.holder().pid, std::process::id());

    let refused = Lock::acquire(&path, false).unwrap_err();
    match &refused {
        LockError::Held {
            holder: Some(holder),
            ..
        } => assert_eq!(holder.pid, std::process::id()),
        other => panic!("{other}"),
    }
    assert!(
        refused
            .to_string()
            .contains(&std::process::id().to_string()),
        "{refused}"
    );
    assert!(path.exists(), "a refusal never removes the live lock");
}

#[test]
fn a_lock_left_by_a_crashed_process_does_not_block_a_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let gone = Holder {
        pid: DEAD_PID,
        name: "eqld".into(),
    };
    std::fs::write(&path, serde_json::to_vec(&gone).unwrap()).unwrap();

    let taken = Lock::acquire(&path, false).unwrap();
    assert_eq!(taken.holder().pid, std::process::id());
}

#[test]
fn a_pid_that_now_belongs_to_something_else_does_not_block_a_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(
        &path,
        serde_json::to_vec(&Holder {
            pid: std::process::id(),
            name: "eqgame.exe".into(),
        })
        .unwrap(),
    )
    .unwrap();
    assert!(Lock::acquire(&path, false).is_ok());
}

#[test]
fn a_lock_naming_our_own_pid_is_stale() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, serde_json::to_vec(&me()).unwrap()).unwrap();
    let taken = Lock::acquire(&path, false).unwrap();
    assert_eq!(taken.holder().pid, std::process::id());
}

#[test]
fn a_truncated_lock_file_is_taken_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, b"{").unwrap();
    assert!(Lock::acquire(&path, false).is_ok());
}

#[test]
fn force_takes_the_lock_from_a_live_holder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let _held = Lock::acquire(&path, false).unwrap();
    assert!(Lock::acquire(&path, true).is_ok());
}

#[test]
fn the_lock_is_released_when_the_daemon_exits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    {
        let _held = Lock::acquire(&path, false).unwrap();
        assert!(path.exists());
    }
    if cfg!(unix) {
        assert!(!path.exists(), "a normal exit removes it");
    }
    assert!(
        Lock::acquire(&path, false).is_ok(),
        "and the next start is not refused"
    );
}

#[test]
fn a_lock_already_taken_over_is_not_removed_by_the_instance_that_lost_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let lost = Lock::acquire(&path, false).unwrap();
    let winner = Lock::acquire(&path, true).unwrap();
    drop(lost);
    assert!(path.exists());
    assert!(
        matches!(Lock::acquire(&path, false), Err(LockError::Held { .. })),
        "the winner still holds it"
    );
    drop(winner);
    assert!(Lock::acquire(&path, false).is_ok());
}

#[test]
fn a_lock_whose_holder_died_without_cleaning_up_does_not_block_a_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    {
        let mut crashed = File::create(&path).unwrap();
        crashed.try_lock().unwrap();
        crashed
            .write_all(&serde_json::to_vec(&me()).unwrap())
            .unwrap();
    }
    assert!(path.exists(), "nothing cleaned the file up");
    assert!(Lock::acquire(&path, false).is_ok());
}

#[test]
fn the_directory_is_created_if_it_is_not_there_yet() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join(FILE_NAME);
    let _held = Lock::acquire(&path, false).unwrap();
    assert!(path.exists());
}
