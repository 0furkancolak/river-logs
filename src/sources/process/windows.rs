//! A job object holds the command and everything that it starts.

use std::io;
use std::process::{Child, ExitStatus};

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::Output;
use super::job::Job;

/// A child process and its descendants. Dropping it ends all of them.
pub struct ProcessGroup {
    leader: Child,
    job: Job,
}

impl ProcessGroup {
    /// The command gets a console that nobody sees, so it cannot draw on the screen. Its console
    /// is also out of reach for Ctrl+Break, the only way to ask a program to end by itself.
    pub fn spawn(program: &str, args: &[String]) -> io::Result<Self> {
        let (job, leader) = Job::spawn(&mut super::prepare(program, args), CREATE_NO_WINDOW)?;
        Ok(Self { leader, job })
    }

    pub fn take_output(&mut self) -> Output {
        super::take_output(&mut self.leader)
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.leader.try_wait()
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        // If this fails, closing the job right after it ends the processes too.
        if self.job.kill().is_ok() {
            let _ = self.leader.wait();
        }
    }
}
