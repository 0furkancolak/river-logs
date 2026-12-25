//! Starts a command so that everything it starts can be ended with it. Works on Linux and macOS.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::launch;
use rustix::process::{Pid, Signal, kill_process_group, setsid, test_kill_process_group};

/// Time between SIGTERM and SIGKILL.
const TERMINATION_GRACE: Duration = Duration::from_secs(1);
const EXIT_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// A child process and its descendants. Dropping it ends all of them.
pub struct ProcessGroup {
    leader: Child,
    group: Pid,
}

impl ProcessGroup {
    pub fn spawn(program: &str, args: &[String]) -> io::Result<Self> {
        let mut command = Command::new(program);
        command
            .args(args)
            .env("PATH", launch::command_path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // SAFETY: setsid is async-signal-safe and the closure does not touch memory of the parent.
        unsafe { command.pre_exec(start_session) };
        let leader = command.spawn()?;
        let group = Pid::from_child(&leader);
        Ok(Self { leader, group })
    }

    pub fn take_output(&mut self) -> (Option<ChildStdout>, Option<ChildStderr>) {
        (self.leader.stdout.take(), self.leader.stderr.take())
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.leader.try_wait()
    }

    fn wait_until_gone(&mut self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        loop {
            // An ended leader stays in the group until it is waited for.
            let leader_ended = !matches!(self.leader.try_wait(), Ok(None));
            if leader_ended && test_kill_process_group(self.group).is_err() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(EXIT_CHECK_INTERVAL);
        }
    }
}

/// Makes the child leader of its own process group. Being without a terminal also makes `ssh`
/// fail with an error instead of asking for a password on top of the screen.
fn start_session() -> io::Result<()> {
    setsid()?;
    Ok(())
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        // Signals fail only when the group is already gone.
        let _ = kill_process_group(self.group, Signal::TERM);
        if !self.wait_until_gone(TERMINATION_GRACE) {
            let _ = kill_process_group(self.group, Signal::KILL);
            let _ = self.leader.wait();
        }
    }
}
