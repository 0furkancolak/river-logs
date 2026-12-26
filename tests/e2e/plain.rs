//! Runs the real program without a terminal.

use std::fs;
use std::io::{Read, Write};
use std::process::Stdio;

use crate::support::{
    TempDir, Viewer, append, ask_to_end, job_config, program, wait_for_exit, wait_until_process_is_gone,
};

/// How the system describes a file that is not there, or whose directory is not there.
const NOT_FOUND: &str = if cfg!(windows) { "The system cannot find the" } else { "No such file" };

#[test]
fn merges_files_and_commands_with_their_names() {
    let dir = TempDir::new();
    dir.write("api.log", "{\"time\":\"10:00\",\"level\":\"info\",\"msg\":\"ready\",\"port\":80}\n");
    let web = dir.write("web.log", "\u{1b}[32mplain\u{1b}[0m line\n");
    let job = job_config("echo from command; exec sleep 300", "echo \"from command\"; sleep 300");
    let config = dir.write("sources.toml", &format!("[[source]]\nname = 'api'\nfile = 'api.log'\n{job}"));
    let viewer = Viewer::start(program().arg("--config").arg(config).arg(web));
    let mut lines = [viewer.next_line(), viewer.next_line(), viewer.next_line()];
    lines.sort();
    assert_eq!(lines, ["api     | 10:00 INFO  ready", "job     | from command", "web.log | plain line"]);
}

#[test]
fn filters_by_text_and_level() {
    let dir = TempDir::new();
    let log =
        dir.write("a.log", "INFO disk ok\nERROR network\n{\"level\":\"error\",\"msg\":\"Disk full\"}\n");
    let viewer = Viewer::start(program().args(["--filter", "disk", "--level", "warn"]).arg(log));
    assert_eq!(viewer.next_line(), "a.log | ERROR Disk full");
}

#[test]
fn follows_through_rotation_and_truncation() {
    let dir = TempDir::new();
    let log = dir.write("a.log", "old\nstart\n");
    let viewer = Viewer::start(program().args(["--lines", "1"]).arg(&log));
    assert_eq!(viewer.next_line(), "a.log | start");

    fs::rename(&log, dir.path("a.log.1")).unwrap();
    append(&log, "after the rotation\n");
    assert_eq!(viewer.next_line(), "a.log | after the rotation");

    fs::write(&log, "short\n").unwrap();
    assert_eq!(viewer.next_line(), "a.log | short");
}

#[test]
fn restarts_a_dropped_command() {
    let dir = TempDir::new();
    let config = dir.write("s.toml", &job_config("echo up; kill -9 $$", "echo up; exit 9"));
    let reason = if cfg!(windows) { "exit code: 9" } else { "signal: 9" };
    let viewer = Viewer::start(program().arg("-c").arg(config));
    assert_eq!(viewer.next_line(), "job | up");
    let notice = viewer.next_notice();
    assert!(notice.contains(reason) && notice.ends_with("restarting in 1 s"), "{notice}");
    assert_eq!(viewer.next_line(), "job | up");
    assert!(viewer.next_notice().ends_with("restarting in 2 s"));
}

#[cfg(unix)]
#[test]
fn signals_end_the_program_and_its_commands() {
    use rustix::process::Signal;

    for signal in [Signal::TERM, Signal::INT, Signal::HUP] {
        let dir = TempDir::new();
        let config = dir.write("s.toml", &job_config("sleep 300 & echo $!; echo $$; wait", ""));
        let mut viewer = Viewer::start(program().arg("-c").arg(config));
        let pids = [viewer.next_line(), viewer.next_line()];
        viewer.signal(signal);
        assert!(viewer.wait().success());
        pids.iter().for_each(|line| wait_until_process_is_gone(line.trim_start_matches("job | ")));
    }
}

#[cfg(windows)]
#[test]
fn ctrl_break_ends_the_program_and_its_commands() {
    let dir = TempDir::new();
    let script =
        "(Start-Process ping \"-n 300 127.0.0.1\" -WindowStyle Hidden -PassThru).Id; $PID; sleep 300";
    let config = dir.write("s.toml", &job_config("", script));
    let mut viewer = Viewer::start(program().arg("-c").arg(config));
    let pids = [viewer.next_line(), viewer.next_line()];
    viewer.press_ctrl_break();
    assert!(viewer.wait().success());
    pids.iter().for_each(|line| wait_until_process_is_gone(line.trim_start_matches("job | ")));
}

/// Nobody can end the commands then, except the system.
#[cfg(windows)]
#[test]
fn killing_the_program_ends_its_commands() {
    let dir = TempDir::new();
    let config = dir.write("s.toml", &job_config("", "$PID; sleep 300"));
    let mut viewer = Viewer::start(program().arg("-c").arg(config));
    let line = viewer.next_line();
    viewer.kill();
    assert!(!viewer.wait().success());
    wait_until_process_is_gone(line.trim_start_matches("job | "));
}

#[test]
fn a_reader_that_does_not_read_cannot_block_the_exit() {
    let dir = TempDir::new();
    let pid_file = dir.path("pid");
    let config = dir.write(
        "s.toml",
        &job_config(
            &format!("echo $$ > {}; exec yes", pid_file.display()),
            &format!("Set-Content {} $PID; while (1) {{ echo y }}", pid_file.display()),
        ),
    );
    let mut child =
        program().arg("-c").arg(config).stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
    // Proves that lines flow. The rest is left unread until the pipe is full.
    child.stdout.as_mut().unwrap().read_exact(&mut [0; 4096]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    ask_to_end(&child).unwrap();
    assert!(wait_for_exit(&mut child).success());
    wait_until_process_is_gone(&fs::read_to_string(pid_file).unwrap());
}

#[test]
fn a_closed_output_ends_the_program_quietly() {
    let dir = TempDir::new();
    let config = dir.write("s.toml", &job_config("exec yes", "while (1) { echo y }"));
    let mut child = program()
        .arg("-c")
        .arg(config)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    assert!(wait_for_exit(&mut child).success());
    let mut errors = String::new();
    child.stderr.take().unwrap().read_to_string(&mut errors).unwrap();
    assert_eq!(errors, "");
}

#[test]
fn bad_input_fails_with_a_reason() {
    let dir = TempDir::new();
    let broken = dir.write("broken.toml", "[[source]\n");
    let cases = [
        (vec![], "no sources given"),
        (vec!["--config".into(), dir.path("missing.toml")], NOT_FOUND),
        (vec!["--config".into(), broken], "TOML parse error"),
        (vec!["--regex".into(), "--filter=(".into(), "a.log".into()], "bad regular expression"),
    ];
    for (args, reason) in cases {
        let output = program().args(args).stdin(Stdio::null()).output().unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(errors.contains(reason), "{errors}");
    }
}

#[test]
fn a_missing_file_of_the_config_is_reported_with_its_path() {
    let dir = TempDir::new();
    let config = dir.write("s.toml", "[[source]]\nname = 'api'\nfile = 'logs/api.log'\n");
    let viewer = Viewer::start(program().arg(format!("--config={}", config.display())));
    let notice = viewer.next_notice();
    let path = dir.path("logs/api.log");
    assert!(notice.starts_with(&format!("api | -- {}: {NOT_FOUND}", path.display())), "{notice}");
}

#[test]
fn reads_the_standard_input_to_its_end() {
    let mut child = program()
        .args(["-", "--level=warn"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"INFO a\nlevel=warn b\n\x1b[31mERROR c").unwrap();
    assert!(wait_for_exit(&mut child).success());
    let output = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "stdin | level=warn b\nstdin | ERROR c\n");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "stdin | -- the input ended\n");
}

#[test]
fn filters_with_expressions_and_in_fields() {
    let dir = TempDir::new();
    let log = dir.write(
        "a.log",
        "{\"msg\":\"one\",\"status\":500}\n{\"msg\":\"two\",\"status\":503}\n{\"msg\":\"three\",\"status\":200}\n",
    );
    let options = ["--regex", "--fields", "--filter=^status=5", "--exclude", "^one$"];
    let viewer = Viewer::start(program().args(options).arg(log));
    assert_eq!(viewer.next_line(), "a.log | two");
}

#[cfg(not(feature = "gui"))]
#[test]
fn the_window_option_explains_how_to_get_a_window() {
    let output = program().args(["--gui", "a.log"]).stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("--features gui"));
}

#[test]
fn a_stack_trace_follows_its_record_through_the_filter() {
    let dir = TempDir::new();
    let log = dir.write(
        "a.log",
        "INFO fine\n  detail\nERROR failed\n  at Main.java:7\n  at secret\nINFO fine again\nERROR last\n",
    );
    let args = ["--level", "error", "--exclude", "secret"];
    let viewer = Viewer::start(program().args(args).arg(&log));
    let lines = [viewer.next_line(), viewer.next_line(), viewer.next_line()];
    assert_eq!(lines, ["a.log | ERROR failed", "a.log |   at Main.java:7", "a.log | ERROR last"]);

    let viewer = Viewer::start(program().args(args).arg("--split-lines").arg(log));
    assert_eq!([viewer.next_line(), viewer.next_line()], ["a.log | ERROR failed", "a.log | ERROR last"]);
}

#[test]
fn shows_only_lines_with_the_wanted_field_values() {
    let dir = TempDir::new();
    let log = dir.write(
        "a.log",
        "{\"msg\":\"a\",\"status\":200}\n{\"msg\":\"b\",\"status\":500}\n{\"msg\":\"c\",\"status\":503}\nplain\n",
    );
    let rules = ["--where", "status=500", "-w", "status=503", "-w", "msg!=b"];
    assert_eq!(Viewer::start(program().args(rules).arg(log)).next_line(), "a.log | c");
}

#[test]
fn key_value_lines_have_fields_too() {
    let dir = TempDir::new();
    let log = dir.write(
        "a.log",
        "status=200 is fine\n\
         level=info status=500 err=\"connection lost\"\n\
         2026-03-04T12:00:01Z level=info route=/a status=200\n",
    );
    let viewer = Viewer::start(program().args(["--where", "status=200"]).arg(&log));
    assert_eq!(viewer.next_line(), "a.log | 2026-03-04T12:00:01Z level=info route=/a status=200");
    let args = ["--fields", "--filter", "err=connection lost"];
    let viewer = Viewer::start(program().args(args).arg(log));
    assert_eq!(viewer.next_line(), "a.log | level=info status=500 err=\"connection lost\"");
}

#[test]
fn an_alert_is_written_to_the_error_output() {
    let dir = TempDir::new();
    let log = dir.write("a.log", "panic before the start\n");
    let viewer = Viewer::start(program().args(["--alert", "PANIC"]).arg(&log));
    assert_eq!(viewer.next_line(), "a.log | panic before the start");
    std::thread::sleep(std::time::Duration::from_millis(2300));
    append(&log, "kernel panic\n");
    assert_eq!(viewer.next_notice(), "a.log | -- alert: kernel panic");
}

#[test]
fn options_that_need_a_view_and_unknown_saved_filters_are_explained() {
    for (args, reason) in [
        (&["--sort", "a.log"][..], "need the screen or the window"),
        (&["--columns", "status", "a.log"], "need the screen or the window"),
        (&["--saved", "nothing", "a.log"], "no filter named \"nothing\""),
    ] {
        let output = program().args(args).stdin(Stdio::null()).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(reason), "{args:?} gave {error}");
    }
}
