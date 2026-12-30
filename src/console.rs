//! Consoles of a binary that is both a window and a command line tool.
//!
//! Such a binary is built for the Windows GUI subsystem
//! (`#![windows_subsystem = "windows"]`), so that Windows never opens a console
//! by itself, and takes one here, only where one is wanted.

/// Gives the process a console window of its own.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn open() {
    use windows_sys::Win32::System::Console::AllocConsole;

    // SAFETY: no arguments and no invariants; failing means there is a console
    // already.
    unsafe { AllocConsole() };
}

/// For commands: writes to the terminal that started the program. With no
/// terminal and no redirected output, `or_open` gives the command a console of
/// its own.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn attach(or_open: bool) {
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE},
    };

    // SAFETY: both calls take plain values; redirected handles are left as they
    // are.
    let attached = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } != 0;
    // SAFETY: as above.
    let output = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if !attached && or_open && (output.is_null() || output == INVALID_HANDLE_VALUE) {
        open();
    }
}

/// Does nothing: only Windows has consoles to ask for.
#[cfg(not(windows))]
pub fn open() {}

/// Does nothing: only Windows has consoles to ask for.
#[cfg(not(windows))]
pub fn attach(_or_open: bool) {}
