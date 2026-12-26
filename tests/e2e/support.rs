//! Helpers shared by the end-to-end tests.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

pub const PATIENCE: Duration = Duration::from_secs(15);
const CHECK_INTERVAL: Duration = Duration::from_millis(20);
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// The program with a settings directory that does not exist, so that no test uses the real one.
pub fn program() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_river-logs"));
    command.env("XDG_CONFIG_HOME", std::env::temp_dir().join("river-logs-e2e-without-settings"));
    // Ctrl+Break is sent to a process group, which must not contain the tests.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NEW_PROCESS_GROUP);
    command
}

/// A config file with one command. The scripts do the same in `sh` and in PowerShell. They must not
/// contain single quotes.
pub fn job_config(unix_script: &str, windows_script: &str) -> String {
    let command = match cfg!(windows) {
        true => format!("'powershell', '-NoProfile', '-Command', '{windows_script}'"),
        false => format!("'sh', '-c', '{unix_script}'"),
    };
    format!("[[source]]\nname = 'job'\ncommand = [{command}]\n")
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

    #[cfg(unix)]
    pub fn signal(&self, signal: rustix::process::Signal) {
        rustix::process::kill_process(rustix::process::Pid::from_child(&self.child), signal).unwrap();
    }

    #[cfg(windows)]
    pub fn press_ctrl_break(&self) {
        ask_to_end(&self.child).unwrap();
    }

    #[cfg(windows)]
    pub fn kill(&mut self) {
        self.child.kill().unwrap();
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

/// SIGTERM, or what Ctrl+Break does in a console.
#[cfg(unix)]
pub fn ask_to_end(child: &Child) -> std::io::Result<()> {
    use rustix::process::{Pid, Signal, kill_process};

    Ok(kill_process(Pid::from_child(child), Signal::TERM)?)
}

#[cfg(windows)]
pub fn ask_to_end(child: &Child) -> std::io::Result<()> {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};

    // SAFETY: the call takes no pointers, and the child leads a process group of its own.
    match unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, child.id()) } {
        0 => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// Asks the program to end, because only then does it end its own commands. Kills it if it hangs.
pub fn stop(child: &mut Child) {
    if let Ok(None) = child.try_wait() {
        let _ = ask_to_end(child);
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
    let pid = pid.trim();
    wait_until("the child process is gone", || !is_running(pid));
}

#[cfg(unix)]
fn is_running(pid: &str) -> bool {
    use rustix::process::{Pid, test_kill_process};

    test_kill_process(Pid::from_raw(pid.parse().unwrap()).unwrap()).is_ok()
}

#[cfg(windows)]
fn is_running(pid: &str) -> bool {
    let filter = format!("PID eq {}", pid.parse::<u32>().unwrap());
    let found = Command::new("tasklist").args(["/NH", "/FI", &filter]).output().unwrap();
    String::from_utf8_lossy(&found.stdout).contains(pid)
}

pub fn wait_until(what: &str, mut is_done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_done() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        thread::sleep(CHECK_INTERVAL);
    }
}
