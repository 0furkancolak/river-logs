use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;

use rustix::process::{Pid, test_kill_process};

use super::super::test_sink;
use super::*;
use crate::entry::LogEntry;

const PATIENCE: Duration = Duration::from_secs(10);

fn shell(script: &str) -> Vec<String> {
    ["sh", "-c", script].map(String::from).to_vec()
}

fn next_line(entries: &Receiver<LogEntry>) -> String {
    entries.recv_timeout(PATIENCE).unwrap().to_string()
}

fn wait_until_gone(pid: &str) {
    let pid = Pid::from_raw(pid.parse().unwrap()).unwrap();
    let deadline = Instant::now() + PATIENCE;
    while test_kill_process(pid).is_ok() {
        assert!(Instant::now() < deadline, "process {pid:?} is still there");
        thread::sleep(EXIT_CHECK_INTERVAL);
    }
}

#[test]
fn delivers_both_outputs_and_the_unfinished_last_line() {
    let (sink, entries) = test_sink();
    let outcome = run_once(&shell("echo out; echo err >&2; printf last; exit 3"), &sink).unwrap();
    let mut lines: Vec<String> = entries.try_iter().map(|entry| entry.to_string()).collect();
    lines.sort();
    assert_eq!(lines, ["err", "last", "out"]);
    assert_eq!(outcome, "command ended (exit status: 3)");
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
    let runner = thread::spawn(move || keep_running(&shell("echo hello"), &sink));
    assert_eq!(next_line(&entries), "hello");
    assert_eq!(next_line(&entries), "-- command ended (exit status: 0), restarting in 1 s");
    assert_eq!(state.get(), SourceState::Interrupted);
    assert_eq!(next_line(&entries), "hello");
    assert_eq!(next_line(&entries), "-- command ended (exit status: 0), restarting in 2 s");
    stop.store(true, Ordering::Relaxed);
    runner.join().unwrap();
}

#[test]
fn stopping_ends_a_command_that_ignores_sigterm_and_its_children() {
    let (sink, entries) = test_sink();
    let stop = sink.stop.clone();
    let script = "trap '' TERM; sleep 300 & echo $!; echo $$; while :; do sleep 0.1; done";
    let runner = thread::spawn(move || keep_running(&shell(script), &sink));
    let pids = [next_line(&entries), next_line(&entries)];
    stop.store(true, Ordering::Relaxed);
    runner.join().unwrap();
    pids.iter().for_each(|pid| wait_until_gone(pid));
}

#[test]
fn a_background_child_does_not_outlive_its_command() {
    let (sink, entries) = test_sink();
    run_once(&shell("sleep 300 & echo $!"), &sink).unwrap();
    wait_until_gone(&next_line(&entries));
}

#[test]
fn a_full_channel_does_not_block_stopping() {
    let (sink, _entries) = test_sink();
    let stop = sink.stop.clone();
    let runner = thread::spawn(move || keep_running(&shell("yes"), &sink));
    thread::sleep(Duration::from_millis(300));
    stop.store(true, Ordering::Relaxed);
    let deadline = Instant::now() + PATIENCE;
    while !runner.is_finished() {
        assert!(Instant::now() < deadline, "the command thread hangs");
        thread::sleep(EXIT_CHECK_INTERVAL);
    }
}
