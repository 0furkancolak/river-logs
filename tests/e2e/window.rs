//! The window. What it shows is tested without a display, in the unit tests.

use std::fs;
#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::support::{
    StopOnDrop, TempDir, ask_to_end, job_config, program, wait_for_exit, wait_until,
    wait_until_process_is_gone,
};

#[cfg(target_os = "linux")]
#[test]
fn a_missing_display_is_explained() {
    let mut command = program();
    command.args(["--gui", "a.log"]).env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    let output = command.stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("needs a display"));
}

/// Puts the program where a double click on macOS starts it.
#[cfg(unix)]
fn program_in_bundle(name: &str) -> (Bundle, std::process::Command) {
    use std::process::Command;

    let bundle =
        Bundle(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}.app", std::process::id())));
    let directory = bundle.0.join("Contents/MacOS");
    fs::create_dir_all(&directory).unwrap();
    let program = directory.join("river-logs");
    // A copy could still be open for writing in a process that another test has just forked.
    fs::hard_link(env!("CARGO_BIN_EXE_river-logs"), &program).unwrap();
    // macOS checks a new program at its first start for about two seconds. A signal in that time ends
    // it before it can handle signals.
    assert!(Command::new(&program).arg("--version").output().unwrap().status.success());
    let mut command = Command::new(program);
    command.current_dir("/").env("PATH", "/usr/bin:/bin").stdin(Stdio::null());
    (bundle, command)
}

#[cfg(unix)]
struct Bundle(PathBuf);

#[cfg(unix)]
impl Drop for Bundle {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_double_click_asks_for_the_window() {
    let (_bundle, mut command) = program_in_bundle("without-display");
    let output = command.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let expected = if cfg!(feature = "gui") { "needs a display" } else { "has no window" };
    assert!(String::from_utf8(output.stderr).unwrap().contains(expected));
}

#[cfg(unix)]
#[test]
#[ignore = "opens a window, so it needs a display"]
fn a_double_click_opens_a_window_that_waits_for_files() {
    let dir = TempDir::new();
    let (_bundle, mut command) = program_in_bundle("with-display");
    command.env("HOME", dir.path("")).env("XDG_CONFIG_HOME", dir.path("config"));
    let mut viewer = command.spawn().map(StopOnDrop).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    if let Some(status) = viewer.0.try_wait().unwrap() {
        panic!("the window closed by itself: {status}");
    }
    ask_to_end(&viewer.0).unwrap();
    assert!(wait_for_exit(&mut viewer.0).success());
}

#[test]
#[ignore = "opens a window, so it needs a display"]
fn the_window_stays_open_and_leaves_no_command_behind() {
    let dir = TempDir::new();
    let pid_file = dir.path("pid");
    let config = dir.write(
        "s.toml",
        &job_config(
            &format!("echo $$ > {}; exec sleep 300", pid_file.display()),
            &format!("Set-Content {} $PID; sleep 300", pid_file.display()),
        ),
    );
    let mut viewer = program()
        .arg("--gui")
        .arg("-c")
        .arg(config)
        .env("XDG_CONFIG_HOME", dir.path("config"))
        .stdin(Stdio::null())
        .spawn()
        .map(StopOnDrop)
        .unwrap();
    wait_until("the command runs", || fs::read_to_string(&pid_file).is_ok_and(|pid| pid.ends_with('\n')));
    std::thread::sleep(std::time::Duration::from_secs(2));
    if let Some(status) = viewer.0.try_wait().unwrap() {
        panic!("the window closed by itself: {status}");
    }

    ask_to_end(&viewer.0).unwrap();
    let status = wait_for_exit(&mut viewer.0);
    assert!(status.success(), "{status}");
    wait_until_process_is_gone(&fs::read_to_string(pid_file).unwrap());
}
