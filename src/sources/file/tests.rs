use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;

use super::super::test_sink;
use super::open_log::last_lines_offset;
use super::*;
use crate::entry::LogEntry;

/// How the system describes a file that is not there.
const NO_SUCH_FILE: &str = if cfg!(windows) { "The system cannot find the file" } else { "No such file" };

/// A directory that is removed at the end of the test.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique = format!("river-logs-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(unique);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn log(&self) -> PathBuf {
        self.0.join("app.log")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn append(path: &Path, text: &str) {
    let mut file = OpenOptions::new().append(true).create(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

/// Polls once and returns what was delivered.
fn poll(follower: &mut Follower, entries: &Receiver<LogEntry>) -> Vec<String> {
    follower.poll().unwrap();
    entries.try_iter().map(|entry| entry.to_string()).collect()
}

#[test]
fn starts_with_the_last_lines_and_follows() {
    let dir = TempDir::new();
    append(&dir.log(), "one\ntwo\nthree\n");
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.log(), 2, &sink);
    assert_eq!(poll(&mut follower, &entries), ["two", "three"]);
    append(&dir.log(), "four\nfi");
    assert_eq!(poll(&mut follower, &entries), ["four"]);
    append(&dir.log(), "ve\n");
    assert_eq!(poll(&mut follower, &entries), ["five"]);
}

#[test]
fn finds_the_last_lines_across_blocks() {
    let dir = TempDir::new();
    let text: String = (0..30_000).map(|number| format!("line {number}\n")).collect();
    append(&dir.log(), &text);
    let file = File::open(dir.log()).unwrap();
    let tail = |count| &text[last_lines_offset(&file, count).unwrap() as usize..];
    assert_eq!(tail(0), "");
    assert_eq!(tail(1), "line 29999\n");
    assert_eq!(tail(20_000).lines().count(), 20_000);
    assert_eq!(tail(20_000).lines().next(), Some("line 10000"));
    assert_eq!(tail(30_000), text);
    assert_eq!(tail(50_000), text);
}

#[test]
fn survives_rotation_without_losing_late_lines() {
    let dir = TempDir::new();
    let rotated = dir.0.join("app.log.1");
    append(&dir.log(), "before\n");
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.log(), 10, &sink);
    assert_eq!(poll(&mut follower, &entries), ["before"]);

    fs::rename(dir.log(), &rotated).unwrap();
    append(&dir.log(), "");
    append(&rotated, "late\n");
    assert_eq!(poll(&mut follower, &entries), ["late"]);

    append(&rotated, "unfinished");
    append(&dir.log(), "after\n");
    assert_eq!(poll(&mut follower, &entries), ["after"]);
    append(&rotated, " no more\nlast");
    append(&dir.log(), "more\n");
    assert_eq!(poll(&mut follower, &entries), ["unfinished no more", "more"]);
}

#[test]
fn a_rotated_file_is_closed_after_a_while() {
    let dir = TempDir::new();
    let rotated = dir.0.join("app.log.1");
    append(&dir.log(), "before\nunfinished");
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.log(), 10, &sink);
    assert_eq!(poll(&mut follower, &entries), ["before"]);
    fs::rename(dir.log(), &rotated).unwrap();
    append(&dir.log(), "after\n");
    assert_eq!(poll(&mut follower, &entries), ["after"]);

    let later: Vec<String> = (0..POLLS_AFTER_ROTATION).flat_map(|_| poll(&mut follower, &entries)).collect();
    assert_eq!(later, ["unfinished"]);
    assert!(follower.rotated.is_none());
    append(&rotated, "\ntoo late\n");
    assert!(poll(&mut follower, &entries).is_empty());
}

#[test]
fn a_second_rotation_keeps_the_unfinished_line_of_the_first() {
    let dir = TempDir::new();
    append(&dir.log(), "one");
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.log(), 10, &sink);
    assert!(poll(&mut follower, &entries).is_empty());
    for (name, text) in [("app.log.1", "two\n"), ("app.log.2", "three\n")] {
        fs::rename(dir.log(), dir.0.join(name)).unwrap();
        append(&dir.log(), text);
        follower.poll().unwrap();
    }
    let lines: Vec<String> = entries.try_iter().map(|entry| entry.to_string()).collect();
    assert_eq!(lines, ["two", "one", "three"]);
}

#[test]
fn starts_over_after_truncation() {
    let dir = TempDir::new();
    append(&dir.log(), "a long first line\nrest");
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.log(), 10, &sink);
    assert_eq!(poll(&mut follower, &entries), ["a long first line"]);
    fs::write(dir.log(), "new\n").unwrap();
    assert_eq!(poll(&mut follower, &entries), ["rest", "new"]);
}

#[test]
fn reports_a_missing_file_once_and_reads_it_in_full_when_it_appears() {
    let dir = TempDir::new();
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.log(), 1, &sink);
    let notices = poll(&mut follower, &entries);
    assert_eq!(notices.len(), 1);
    let expected_start = format!("-- {}: {NO_SUCH_FILE}", dir.log().display());
    assert!(notices[0].starts_with(&expected_start), "{notices:?}");
    assert!(notices[0].ends_with("waiting for the file"), "{notices:?}");
    assert_eq!(sink.state.get(), SourceState::Interrupted);
    assert!(poll(&mut follower, &entries).is_empty());
    append(&dir.log(), "one\ntwo\n");
    assert_eq!(poll(&mut follower, &entries), ["one", "two"]);
    assert_eq!(sink.state.get(), SourceState::Running);

    fs::remove_file(dir.log()).unwrap();
    assert_eq!(poll(&mut follower, &entries).len(), 1);
}

#[test]
fn refuses_what_is_not_a_regular_file() {
    let dir = TempDir::new();
    let (sink, entries) = test_sink();
    let mut follower = Follower::new(dir.0.clone(), 1, &sink);
    let expected = format!("-- {}: not a regular file, waiting for the file", dir.0.display());
    assert_eq!(poll(&mut follower, &entries), [expected]);
}

fn compress(text: &str) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

fn read_compressed(content: &[u8], last_lines: usize) -> Vec<String> {
    let dir = TempDir::new();
    let path = dir.0.join("app.log.2.gz");
    fs::write(&path, content).unwrap();
    let (sink, receiver) = test_sink();
    follow(path, last_lines, &sink);
    assert_eq!(sink.state.get(), SourceState::Ended);
    receiver.try_iter().map(|entry| entry.to_string()).collect()
}

#[test]
fn a_compressed_file_is_read_once_from_its_last_lines() {
    let content = compress("one\ntwo\nthree");
    assert_eq!(read_compressed(&content, 2), ["two", "three", "-- the compressed file ended"]);
    let parts = [compress("one\ntw"), compress("o\n")].concat();
    assert_eq!(read_compressed(&parts, 9), ["one", "two", "-- the compressed file ended"]);
    assert_eq!(read_compressed(&content, 0), ["-- the compressed file ended"]);
}

#[test]
fn a_damaged_compressed_file_is_reported() {
    let content = compress(&"line\n".repeat(100));
    let lines = read_compressed(&content[..content.len() - 9], 1000);
    assert!(lines.last().unwrap().contains("damaged gzip file"), "{lines:?}");
}
