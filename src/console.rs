//! The console window of a binary that is also a command line tool.

/// Closes the console if Windows opened it only for this process, as it does
/// for a start from Explorer or at sign-in. A terminal the user typed into is
/// left alone.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn detach_if_own() {
    use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};

    let mut processes = [0_u32; 2];
    // SAFETY: the pointer and the length describe `processes`, which outlives
    // the call.
    let count = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) };
    if count == 1 {
        // SAFETY: no arguments and no invariants; a failure changes nothing.
        unsafe { FreeConsole() };
    }
}

/// Does nothing: only Windows opens a console on its own.
#[cfg(not(windows))]
pub fn detach_if_own() {}
