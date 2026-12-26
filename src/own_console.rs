//! The console that Windows opens for a program that was not started from one.

use windows_sys::Win32::System::Console::GetConsoleProcessList;

/// Whether this program is the only one in its console. A shell would be in it too.
pub fn exists() -> bool {
    // Only the number of all processes matters, which does not depend on the room in the list.
    let mut processes = [0; 1];
    // SAFETY: the pointer and the length describe `processes`.
    unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) == 1 }
}

/// Closes the console, which would stay empty beside the window. The console of a shell stays.
#[cfg(feature = "gui")]
pub fn close() {
    if exists() {
        // SAFETY: the call takes nothing. Without a console, writing to it only returns errors.
        unsafe { windows_sys::Win32::System::Console::FreeConsole() };
    }
}
