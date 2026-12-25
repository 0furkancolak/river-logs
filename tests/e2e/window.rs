//! The window. What it shows is tested without a display, in the unit tests.

use std::fs;
use std::process::Stdio;

use rustix::process::{Pid, Signal, kill_process};

use crate::support::{StopOnDrop, TempDir, program, wait_for_exit, wait_until, wait_until_process_is_gone};

#[cfg(target_os = "linux")]
#[test]
fn a_missing_display_is_explained() {
    let mut command = program();
    command.args(["--gui", "a.log"]).env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    let output = command.stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("needs a display"));
}

#[test]
#[ignore = "opens a window, so it needs a display"]
fn the_window_stays_open_and_leaves_no_command_behind() {
    let dir = TempDir::new();
    let pid_file = dir.path("pid");
    let script = format!("echo $$ > {}; exec sleep 300", pid_file.display());
    let config =
        dir.write("s.toml", &format!("[[source]]\nname = 'job'\ncommand = ['sh', '-c', '{script}']\n"));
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

    kill_process(Pid::from_child(&viewer.0), Signal::TERM).unwrap();
    let status = wait_for_exit(&mut viewer.0);
    assert!(status.success(), "{status}");
    wait_until_process_is_gone(&fs::read_to_string(pid_file).unwrap());
}
