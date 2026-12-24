//! Starting with the system, through the per-user `Run` registry key.

use crate::PlatformError;

/// Whether this system can start the application at sign-in.
pub const SUPPORTED: bool = cfg!(windows);

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Adds or removes the entry `name` that starts the running executable with `args`.
#[cfg(windows)]
pub fn set(name: &str, enabled: bool, args: &[&str]) -> Result<(), PlatformError> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let fail = |err: std::io::Error| PlatformError::System {
        what: "cannot change the autostart entry",
        reason: err.to_string(),
    };
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_KEY)
        .map_err(fail)?;
    if enabled {
        let program = std::env::current_exe().map_err(fail)?;
        // Quoted, because the path may contain spaces.
        let mut command = format!("\"{}\"", program.display());
        for arg in args {
            command.push(' ');
            command.push_str(arg);
        }
        key.set_value(name, &command).map_err(fail)
    } else {
        match key.delete_value(name) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(fail(err)),
            _ => Ok(()),
        }
    }
}

/// Adds or removes the entry `name` that starts the running executable with `args`.
#[cfg(not(windows))]
pub fn set(_name: &str, enabled: bool, _args: &[&str]) -> Result<(), PlatformError> {
    // Removing an entry that cannot exist is already done.
    if enabled {
        Err(PlatformError::Unsupported("autostart"))
    } else {
        Ok(())
    }
}
