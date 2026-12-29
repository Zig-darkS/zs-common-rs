#![deny(unsafe_code)]

//! Operating system integration shared by Zig-darkS applications.
//!
//! Every module compiles on all systems; the features themselves exist on Windows.

pub mod autostart;
pub mod console;
#[cfg(feature = "app")]
pub mod debug;
pub mod instance;
pub mod logview;
pub mod menu_theme;
pub mod path;
#[cfg(feature = "app")]
pub mod profiles;
#[cfg(feature = "theme")]
pub mod reset;
#[cfg(feature = "app")]
pub mod settings_ui;
#[cfg(feature = "theme")]
pub mod theme;
#[cfg(feature = "app")]
pub mod tray;
#[cfg(feature = "app")]
pub mod window;

/// Why the system refused.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// The feature exists on Windows only.
    #[error("{0} is only available on Windows")]
    Unsupported(&'static str),
    /// A system call failed.
    #[error("{what}: {reason}")]
    System {
        /// What was being done.
        what: &'static str,
        /// System message.
        reason: String,
    },
}
