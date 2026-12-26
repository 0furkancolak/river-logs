//! Notices when the system asks the program to end, so that it can end its commands first.

use std::io;

use crate::sources::StopFlag;

/// The flag becomes true with the first request.
#[cfg(unix)]
pub fn watch() -> io::Result<StopFlag> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

    let stop = StopFlag::default();
    for signal in [SIGINT, SIGTERM, SIGHUP] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    Ok(stop)
}

/// The flag becomes true with Ctrl+C, Ctrl+Break or when the console is closed.
#[cfg(windows)]
pub fn watch() -> io::Result<StopFlag> {
    use std::sync::OnceLock;
    use std::sync::atomic::Ordering;

    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
    use windows_sys::core::BOOL;

    const HANDLED: BOOL = 1;
    static STOP: OnceLock<StopFlag> = OnceLock::new();

    /// The system calls this in a thread of its own.
    unsafe extern "system" fn request_stop(event: u32) -> BOOL {
        if let Some(stop) = STOP.get() {
            stop.store(true, Ordering::Relaxed);
        }
        if matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
            return HANDLED;
        }
        // The console is closing, and the system ends the program as soon as this returns.
        loop {
            std::thread::park();
        }
    }

    let stop = STOP.get_or_init(StopFlag::default).clone();
    // SAFETY: the function has the signature the system expects and exists as long as the program.
    if unsafe { SetConsoleCtrlHandler(Some(request_stop), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(stop)
}
