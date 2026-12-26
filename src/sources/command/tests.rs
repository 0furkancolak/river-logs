use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;

use super::super::test_sink;
use super::*;
use crate::entry::LogEntry;

const PATIENCE: Duration = Duration::from_secs(10);

/// The word that the standard library puts before the exit code.
const STATUS: &str = if cfg!(windows) { "exit code" } else { "exit status" };

/// A script for `sh`, and one that does the same in PowerShell.
struct Script {
    unix: &'static str,
    windows: &'static str,
}

impl Script {
    fn command(&self) -> Vec<String> {
        match cfg!(windows) {
            true => ["powershell", "-NoProfile", "-Command", self.windows].map(String::from).to_vec(),
            false => ["sh", "-c", self.unix].map(String::from).to_vec(),
        }
    }
}

fn next_line(entries: &Receiver<LogEntry>) -> String {
    entries.recv_timeout(PATIENCE).unwrap().to_string()
}

#[cfg(unix)]
fn is_running(pid: &str) -> bool {
    use rustix::process::{Pid, test_kill_process};

    test_kill_process(Pid::from_raw(pid.parse().unwrap()).unwrap()).is_ok()
}

#[cfg(windows)]
fn is_running(pid: &str) -> bool {
    let filter = format!("PID eq {}", pid.parse::<u32>().unwrap());
    let found = std::process::Command::new("tasklist").args(["/NH", "/FI", &filter]).output().unwrap();
    String::from_utf8_lossy(&found.stdout).contains(pid)
}

fn wait_until_gone(pid: &str) {
    let deadline = Instant::now() + PATIENCE;
    while is_running(pid) {
        assert!(Instant::now() < deadline, "process {pid} is still there");
        thread::sleep(EXIT_CHECK_INTERVAL);
    }
}

#[test]
fn delivers_both_outputs_and_the_unfinished_last_line() {
    let (sink, entries) = test_sink();
    let script = Script {
        unix: "echo out; echo err >&2; printf last; exit 3",
        windows: "'out'; [Console]::Error.WriteLine('err'); [Console]::Write('last'); exit 3",
    };
    let outcome = run_once(&script.command(), &sink).unwrap();
    let mut lines: Vec<String> = entries.try_iter().map(|entry| entry.to_string()).collect();
    lines.sort();
    assert_eq!(lines, ["err", "last", "out"]);
    assert_eq!(outcome, format!("command ended ({STATUS}: 3)"));
}

#[test]
fn reports_a_missing_program_without_its_arguments() {
    let (sink, _entries) = test_sink();
    let command = ["/no/such/program", "--token=secret"].map(String::from);
    let outcome = run_once(&command, &sink).unwrap();
    assert!(outcome.starts_with("cannot start /no/such/program"), "{outcome}");
    assert!(!outcome.contains("secret"));
}

#[test]
fn restarts_after_the_command_ends() {
    let (sink, entries) = test_sink();
    let stop = sink.stop.clone();
    let state = sink.state.clone();
    let script = Script { unix: "echo hello", windows: "'hello'" };
    let runner = thread::spawn(move || keep_running(&script.command(), &sink));
    assert_eq!(next_line(&entries), "hello");
    assert_eq!(next_line(&entries), format!("-- command ended ({STATUS}: 0), restarting in 1 s"));
    assert_eq!(state.get(), SourceState::Interrupted);
    assert_eq!(next_line(&entries), "hello");
    assert_eq!(next_line(&entries), format!("-- command ended ({STATUS}: 0), restarting in 2 s"));
    stop.store(true, Ordering::Relaxed);
    runner.join().unwrap();
}

#[test]
fn stopping_ends_a_command_that_ignores_sigterm_and_its_children() {
    let (sink, entries) = test_sink();
    let stop = sink.stop.clone();
    // Windows has no SIGTERM, but the child must be gone there as well.
    let script = Script {
        unix: "trap '' TERM; sleep 300 & echo $!; echo $$; while :; do sleep 0.1; done",
        windows: "(Start-Process ping '-n 300 127.0.0.1' -WindowStyle Hidden -PassThru).Id; $PID; Start-Sleep 300",
    };
    let runner = thread::spawn(move || keep_running(&script.command(), &sink));
    let pids = [next_line(&entries), next_line(&entries)];
    stop.store(true, Ordering::Relaxed);
    runner.join().unwrap();
    pids.iter().for_each(|pid| wait_until_gone(pid));
}

#[test]
fn a_background_child_does_not_outlive_its_command() {
    let (sink, entries) = test_sink();
    let script = Script {
        unix: "sleep 300 & echo $!",
        windows: "(Start-Process ping '-n 300 127.0.0.1' -WindowStyle Hidden -PassThru).Id",
    };
    run_once(&script.command(), &sink).unwrap();
    wait_until_gone(&next_line(&entries));
}

#[test]
fn a_full_channel_does_not_block_stopping() {
    let (sink, _entries) = test_sink();
    let stop = sink.stop.clone();
    let script = Script { unix: "yes", windows: "while (1) { 'y' }" };
    let runner = thread::spawn(move || keep_running(&script.command(), &sink));
    thread::sleep(if cfg!(windows) { Duration::from_secs(5) } else { Duration::from_millis(300) });
    stop.store(true, Ordering::Relaxed);
    let deadline = Instant::now() + PATIENCE;
    while !runner.is_finished() {
        assert!(Instant::now() < deadline, "the command thread hangs");
        thread::sleep(EXIT_CHECK_INTERVAL);
    }
}
