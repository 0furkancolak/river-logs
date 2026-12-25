//! Runs the real program on a pseudo terminal.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::support::{
    StopOnDrop, TempDir, append, program, stop, wait_for_exit, wait_until, wait_until_process_is_gone,
};
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::process::{Pid, Signal, ioctl_tiocsctty, kill_process, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, Winsize, tcgetattr, tcsetwinsize};

const ROWS: usize = 10;
const COLUMNS: usize = 100;
const ENTER_SCREEN: &str = "\u{1b}[?1049h";
const LEAVE_SCREEN: &str = "\u{1b}[?1049l";

struct ScreenViewer {
    child: Child,
    controller: File,
    /// Kept open so that the modes and the last output of the terminal outlive the program.
    _terminal: File,
    output: Arc<Mutex<Vec<u8>>>,
}

impl ScreenViewer {
    fn start(args: &[&str]) -> Self {
        Self::start_command(program().args(args))
    }

    fn start_with_settings(args: &[&str], settings: &Path) -> Self {
        Self::start_command(program().args(args).env("XDG_CONFIG_HOME", settings))
    }

    fn start_command(command: &mut Command) -> Self {
        let (controller, terminal) = open_terminal();
        let end = || Stdio::from(terminal.try_clone().unwrap());
        let child = command.stdin(end()).stdout(end()).stderr(end()).spawn().unwrap();
        Self::attach(child, controller, terminal)
    }

    fn attach(child: Child, controller: File, terminal: File) -> Self {
        let output = Arc::new(Mutex::new(Vec::new()));
        collect(controller.try_clone().unwrap(), output.clone());
        Self { child, controller, _terminal: terminal, output }
    }

    fn press(&mut self, keys: &str) {
        self.controller.write_all(keys.as_bytes()).unwrap();
    }

    fn output(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    /// The visible rows, joined with line breaks.
    fn picture(&self) -> String {
        paint(&self.output())
    }

    fn wait_for(&self, text: &str) {
        wait_until(&format!("the screen shows {text:?}"), || self.picture().contains(text));
    }

    fn assert_terminal_is_restored(&self) {
        wait_until("the program leaves its screen", || self.output().contains(LEAVE_SCREEN));
        // macOS takes the other end away when a program that controls the terminal ends.
        let modes = tcgetattr(&self.controller).unwrap().local_modes;
        assert!(modes.contains(LocalModes::ICANON | LocalModes::ECHO));
    }
}

impl Drop for ScreenViewer {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

fn open_terminal() -> (File, File) {
    let controller: OwnedFd = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    // The program must not inherit this end, or the terminal could never be closed under it.
    fcntl_setfd(&controller, FdFlags::CLOEXEC).unwrap();
    grantpt(&controller).unwrap();
    unlockpt(&controller).unwrap();
    let name = ptsname(&controller, Vec::new()).unwrap().into_string().unwrap();
    let terminal = OpenOptions::new().read(true).write(true).open(name).unwrap();
    let size = Winsize { ws_row: ROWS as u16, ws_col: COLUMNS as u16, ws_xpixel: 0, ws_ypixel: 0 };
    tcsetwinsize(&terminal, size).unwrap();
    (controller.into(), terminal)
}

fn collect(mut controller: File, output: Arc<Mutex<Vec<u8>>>) {
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(count @ 1..) = controller.read(&mut buffer) {
            output.lock().unwrap().extend_from_slice(&buffer[..count]);
        }
    });
}

/// A minimal terminal. The program sends only changed cells, so its raw output is not readable.
/// It understands cursor moves (`ESC [ row ; column H`) and ignores other sequences.
fn paint(output: &str) -> String {
    let mut cells = vec![[' '; COLUMNS]; ROWS];
    let (mut row, mut column) = (0, 0);
    let mut parts = output.split('\u{1b}');
    parts.next();
    for part in parts {
        let end = part.find(|character: char| character.is_ascii_alphabetic()).unwrap_or(part.len());
        let (sequence, rest) = part.split_at(end);
        if rest.starts_with('H') {
            let position = sequence.trim_start_matches('[').split_once(';');
            let (new_row, new_column) = position.unwrap_or(("1", "1"));
            row = new_row.parse::<usize>().unwrap() - 1;
            column = new_column.parse::<usize>().unwrap() - 1;
        }
        for character in rest.chars().skip(1).take(COLUMNS - column) {
            cells[row][column] = character;
            column += 1;
        }
    }
    cells.iter().map(|row| row.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
}

#[test]
fn shows_filters_pauses_and_quits() {
    let dir = TempDir::new();
    let log = dir.write("a.log", "alpha-line\nbeta-line\n");
    let mut viewer = ScreenViewer::start(&[log.to_str().unwrap()]);
    viewer.wait_for("a.log │ beta-line");
    assert!(viewer.output().contains(ENTER_SCREEN));
    viewer.press("/alp\r");
    viewer.wait_for("filter: alp │");
    assert!(!viewer.picture().contains("beta-line"));
    viewer.press(" ");
    viewer.wait_for("PAUSED");
    append(&log, "alpha-while-paused\n");
    viewer.wait_for("+1 new");
    assert!(!viewer.picture().contains("alpha-while-paused"));
    viewer.press(" ");
    viewer.wait_for("alpha-while-paused");
    viewer.press("q");
    assert!(wait_for_exit(&mut viewer.child).success());
    viewer.assert_terminal_is_restored();
}

#[test]
fn a_signal_restores_the_terminal_and_ends_commands() {
    let dir = TempDir::new();
    let script = format!("echo $$ > {}; echo started; exec sleep 300", dir.path("pid").display());
    let config =
        dir.write("s.toml", &format!("[[source]]\nname = 'job'\ncommand = ['sh', '-c', '{script}']\n"));
    let mut viewer = ScreenViewer::start(&["-c", config.to_str().unwrap()]);
    viewer.wait_for("started");
    kill_process(Pid::from_child(&viewer.child), Signal::TERM).unwrap();
    assert!(wait_for_exit(&mut viewer.child).success());
    viewer.assert_terminal_is_restored();
    wait_until_process_is_gone(&std::fs::read_to_string(dir.path("pid")).unwrap());
}

/// Makes the terminal on the standard output the controlling one, as a shell does.
fn take_terminal() -> std::io::Result<()> {
    setsid()?;
    ioctl_tiocsctty(rustix::stdio::stdout())?;
    Ok(())
}

#[test]
fn keys_work_while_the_standard_input_is_a_source() {
    let (controller, terminal) = open_terminal();
    let end = || Stdio::from(terminal.try_clone().unwrap());
    let mut command = program();
    command.arg("-").stdin(Stdio::piped()).stdout(end()).stderr(end());
    // SAFETY: both calls are async-signal-safe and touch no memory of the parent.
    unsafe { command.pre_exec(take_terminal) };
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"piped-line\n").unwrap();
    let mut viewer = ScreenViewer::attach(child, controller, terminal);
    viewer.wait_for("stdin │ piped-line");
    viewer.wait_for("-- the input ended");
    viewer.press("q");
    assert!(wait_for_exit(&mut viewer.child).success());
    viewer.assert_terminal_is_restored();
}

/// Closes the terminal while the program runs, as a closed window or a lost connection does.
fn close_terminal_under_the_program(command: &str, after_closing: impl Fn(&Child)) {
    let dir = TempDir::new();
    let script = format!("echo $$ > {}; echo started; exec {command}", dir.path("pid").display());
    let config =
        dir.write("s.toml", &format!("[[source]]\nname = 'job'\ncommand = ['sh', '-c', '{script}']\n"));
    let (mut controller, terminal) = open_terminal();
    let end = || Stdio::from(terminal.try_clone().unwrap());
    let child = program().arg("-c").arg(config).stdin(end()).stdout(end()).stderr(end()).spawn().unwrap();
    let mut viewer = StopOnDrop(child);
    drop(terminal);

    let mut output = Vec::new();
    while !paint(&String::from_utf8_lossy(&output)).contains("started") {
        let mut buffer = [0; 4096];
        let count = controller.read(&mut buffer).unwrap();
        output.extend_from_slice(&buffer[..count]);
    }
    drop(controller);
    after_closing(&viewer.0);

    // It may report the lost terminal as an error, but it must not crash.
    let status = wait_for_exit(&mut viewer.0);
    assert!(status.code().is_some(), "{status}");
    wait_until_process_is_gone(&std::fs::read_to_string(dir.path("pid")).unwrap());
}

#[test]
fn a_closed_terminal_ends_the_program_and_its_commands() {
    close_terminal_under_the_program("sleep 300", |_| {});
}

#[test]
fn a_terminal_closed_while_lines_arrive_does_not_crash_the_program() {
    close_terminal_under_the_program("sh -c \"while echo started; do sleep 0.02; done\"", |_| {});
}

#[test]
fn a_signal_after_the_terminal_closed_ends_the_program_too() {
    close_terminal_under_the_program("sleep 300", |child| {
        // The program may already have noticed the closed terminal.
        let _ = kill_process(Pid::from_child(child), Signal::HUP);
    });
}

#[test]
fn a_saved_filter_is_there_after_a_restart() {
    let dir = TempDir::new();
    let log = dir.write("a.log", "alpha\nbeta\n");
    let log = log.to_str().unwrap();
    let mut viewer = ScreenViewer::start_with_settings(&[log], &dir.path("config"));
    viewer.wait_for("beta");
    viewer.press("/alp\rSmine\r");
    viewer.wait_for("filter saved as mine");
    viewer.press("q");
    assert!(wait_for_exit(&mut viewer.child).success());

    let viewer = ScreenViewer::start_with_settings(&["--saved", "mine", log], &dir.path("config"));
    viewer.wait_for("filter: alp");
    viewer.wait_for("alpha");
    assert!(!viewer.picture().contains("beta"));
}
