//! Starts a command so that everything it starts can be ended with it.

use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};

use crate::launch;

#[cfg(windows)]
mod job;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::ProcessGroup;
#[cfg(windows)]
pub use windows::ProcessGroup;

type Output = (Option<ChildStdout>, Option<ChildStderr>);

fn prepare(program: &str, args: &[String]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .env("PATH", launch::command_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn take_output(leader: &mut Child) -> Output {
    (leader.stdout.take(), leader.stderr.take())
}
