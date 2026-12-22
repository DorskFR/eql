//! Waiting on what a child process does, never on time.

#![allow(dead_code)]

use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::unix::pipe;

const LOST: Duration = Duration::from_secs(20);

/// A fifo a fake tool writes one line to when it starts. Held open for writing
/// too, so a tool never blocks on it and never sees it close.
pub struct Started {
    path: PathBuf,
    lines: BufReader<pipe::Receiver>,
}

impl Started {
    pub fn new(dir: &Path, name: &str) -> Self {
        let path = dir.join(name);
        let made = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap();
        assert!(made.success());
        let receiver = pipe::OpenOptions::new()
            .read_write(true)
            .open_receiver(&path)
            .unwrap();
        Self {
            path,
            lines: BufReader::new(receiver),
        }
    }

    pub fn path(&self) -> std::path::Display<'_> {
        self.path.display()
    }

    pub async fn line(&mut self) -> String {
        let mut line = String::new();
        tokio::time::timeout(LOST, self.lines.read_line(&mut line))
            .await
            .unwrap_or_else(|_| panic!("nothing started: {}", self.path.display()))
            .unwrap();
        line.trim().to_string()
    }

    pub async fn pid(&mut self) -> u32 {
        self.line().await.parse().unwrap()
    }

    /// Whether nothing has been written that was not read yet.
    pub fn is_silent(&self) -> bool {
        let mut byte = [0];
        self.lines.buffer().is_empty()
            && matches!(
                self.lines.get_ref().try_read(&mut byte),
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock
            )
    }
}

/// Copies a program so that this process never holds the copy open for writing:
/// a sibling test forking at that moment would fail the exec with ETXTBSY.
pub fn copy_program(from: &Path, to: &Path) {
    let copied = std::process::Command::new("cp")
        .args([from, to])
        .status()
        .unwrap();
    assert!(copied.success());
}

/// Runs as `<dir>/<name>` until it is killed; returns once the process list
/// shows that name. A shell, because a multi-call `sleep` refuses another name.
pub fn fake_game(dir: &Path, name: &str) -> Game {
    let exe = dir.join(name);
    copy_program(Path::new("/bin/sh"), &exe);
    let mut child = std::process::Command::new(&exe)
        .args(["-c", "read _"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let comm = format!("/proc/{}/comm", child.id());
    let lost = std::time::Instant::now() + LOST;
    while std::fs::read_to_string(&comm).unwrap().trim() != name {
        assert!(std::time::Instant::now() < lost, "{name} never started");
        std::thread::yield_now();
    }
    assert!(child.try_wait().unwrap().is_none(), "{name} ended at once");
    Game(child)
}

pub struct Game(std::process::Child);

impl Game {
    pub fn quit(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
