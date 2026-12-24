//! Dark popup menus, including tray menus and their submenus.
//!
//! Win32 popup menus are light unless the process opts in through undocumented
//! `uxtheme.dll` functions (ordinals 135 and 136), the same ones Qt and Windows'
//! own apps use. If they are missing (very old Windows) menus stay light.

/// How popup menus are themed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuTheme {
    /// Follow the Windows app theme.
    #[default]
    Auto,
    /// Always dark.
    Dark,
    /// Always light.
    Light,
}

/// Themes every popup menu of this process. Call it before creating the menu.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn apply(theme: MenuTheme) {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    const SET_PREFERRED_APP_MODE: usize = 135;
    const FLUSH_MENU_THEMES: usize = 136;

    // `PreferredAppMode` values.
    let mode: i32 = match theme {
        MenuTheme::Auto => 1,
        MenuTheme::Dark => 2,
        MenuTheme::Light => 3,
    };
    let library: Vec<u16> = "uxtheme.dll\0".encode_utf16().collect();
    // SAFETY: the name is null terminated. The ordinals are looked up at runtime and
    // only called when found, with the signatures `int SetPreferredAppMode(int)` and
    // `void FlushMenuThemes(void)`.
    unsafe {
        let uxtheme = LoadLibraryW(library.as_ptr());
        if uxtheme.is_null() {
            tracing::debug!("uxtheme.dll is not available, menus stay light");
            return;
        }
        if let Some(set) = GetProcAddress(uxtheme, SET_PREFERRED_APP_MODE as *const u8) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            set(mode);
        }
        if let Some(flush) = GetProcAddress(uxtheme, FLUSH_MENU_THEMES as *const u8) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}

/// Does nothing: only Windows needs the opt-in.
#[cfg(not(windows))]
pub fn apply(_theme: MenuTheme) {}
