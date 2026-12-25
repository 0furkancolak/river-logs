//! Helpers shared by the end-to-end tests.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process, test_kill_process};

pub const PATIENCE: Duration = Duration::from_secs(15);
const CHECK_INTERVAL: Duration = Duration::from_millis(20);

/// The program with a settings directory that does not exist, so that no test uses the real one.
pub fn program() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_river-logs"));
    command.env("XDG_CONFIG_HOME", std::env::temp_dir().join("river-logs-e2e-without-settings"));
    command
}

/// A directory that is removed at the end of the test.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique =
            format!("river-logs-e2e-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(unique);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn append(path: &Path, text: &str) {
    let mut file = OpenOptions::new().append(true).create(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

/// A running river-logs in plain mode. It is stopped at the end of the test.
pub struct Viewer {
    child: Child,
    lines: Receiver<String>,
    notices: Receiver<String>,
}

impl Viewer {
    pub fn start(command: &mut Command) -> Self {
        let mut child =
            command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let lines = read_in_background(child.stdout.take().unwrap());
        let notices = read_in_background(child.stderr.take().unwrap());
        Self { child, lines, notices }
    }

    pub fn next_line(&self) -> String {
        self.lines.recv_timeout(PATIENCE).expect("a line on stdout")
    }

    pub fn next_notice(&self) -> String {
        self.notices.recv_timeout(PATIENCE).expect("a line on stderr")
    }

    pub fn signal(&self, signal: Signal) {
        kill_process(Pid::from_child(&self.child), signal).unwrap();
    }

    pub fn wait(&mut self) -> ExitStatus {
        wait_for_exit(&mut self.child)
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

fn read_in_background(pipe: impl Read + Send + 'static) -> Receiver<String> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    receiver
}

/// Stops the program at the end of the test, also when the test fails.
pub struct StopOnDrop(pub Child);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        stop(&mut self.0);
    }
}

/// Asks the program to end, because only then does it end its own commands. Kills it if it hangs.
pub fn stop(child: &mut Child) {
    if let Ok(None) = child.try_wait() {
        let _ = kill_process(Pid::from_child(child), Signal::TERM);
    }
    let deadline = Instant::now() + PATIENCE;
    while let Ok(None) = child.try_wait() {
        if Instant::now() >= deadline {
            let _ = child.kill();
        }
        thread::sleep(CHECK_INTERVAL);
    }
}

pub fn wait_for_exit(child: &mut Child) -> ExitStatus {
    let mut status = None;
    wait_until("the program ends", || {
        status = child.try_wait().unwrap();
        status.is_some()
    });
    status.unwrap()
}

pub fn wait_until_process_is_gone(pid: &str) {
    let pid = Pid::from_raw(pid.trim().parse().unwrap()).unwrap();
    wait_until("the child process is gone", || test_kill_process(pid).is_err());
}

pub fn wait_until(what: &str, mut is_done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_done() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        thread::sleep(CHECK_INTERVAL);
    }
}
