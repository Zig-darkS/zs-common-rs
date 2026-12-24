//! Built-in themes and the user's own `.css` files.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Theme of a new installation: the plain look, following the system.
pub const DEFAULT: &str = "System";

/// Longest theme name.
const MAX_NAME: usize = 48;

/// Name of the theme with the colours of the Zig-darkS logo.
pub const ZIG_DARKS: &str = "Zig darkS\u{2122}";

/// What the theme was called before it got its trademark.
pub const OLD_ZIG_DARK: &str = "Zig Dark";

const SYSTEM: &str = "\
/* The plain look. Follows the dark or light setting of Windows.
   Duplicate this theme to write your own. */
:root { color-scheme: system; }
";

const ZIG_DARK: &str = "\
:root {
  color-scheme: dark;
  --orange: #fe7e1a;
  --blue: #19b5fe;
  --surface: #202226;
  --raised: #2b2e34;
  --line: #3b3f47;
  accent-color: var(--orange);
}

window  { background: var(--surface); color: #d6d8dc; border-radius: 10px; }
toolbar { background: #1a1c1f; }
input   { background: #141518; }

button        { background: var(--raised); border-radius: 6px; }
button:hover  { background: #363a42; border: 1px solid var(--orange); }
button:active { background: #41464f; }

canvas     { background: #16171a; }
grid       { color: #2e3138; }
grid.major { color: #50545d; }

node          { background: var(--surface); border: 1px solid var(--line); border-radius: 8px; }
node-title    { background: var(--raised); }
node:selected { border-color: var(--orange); }

wire      { width: 2.5px; }
pin.audio { background: var(--blue); border-color: #043c6c; }
";

const LIGHT: &str = "\
:root {
  color-scheme: light;
  accent-color: #d9620a;
}

window  { background: #f5f5f3; color: #26272b; border-radius: 8px; }
toolbar { background: #e9e9e6; }
input   { background: #ffffff; }

button { background: #e1e1dd; border-radius: 6px; }

canvas     { background: #fbfbfa; }
grid       { color: #cfcfca; }
grid.major { color: #9b9b95; }

node          { background: #ffffff; border: 1px solid #c9c9c3; border-radius: 8px; }
node-title    { background: #eeeeea; }
node:selected { border-color: #d9620a; }

pin.audio { background: #0b86c4; border-color: #043c6c; }
";

const MIDNIGHT: &str = "\
:root {
  color-scheme: dark;
  --violet: #8b7cf6;
  --cyan: #3dd6d0;
  accent-color: var(--violet);
}

window  { background: #151826; color: #cdd3ea; border-radius: 12px; }
toolbar { background: #101320; }
input   { background: #0c0e18; }

button       { background: #232842; border-radius: 8px; }
button:hover { background: #2e3456; }

canvas     { background: #0d0f1a; }
grid       { color: #20253b; }
grid.major { color: #3a4166; }

node          { background: #171b2c; border: 1px solid #2b3150; border-radius: 12px; }
node-title    { background: #222843; }
node:selected { border-color: var(--violet); }

wire      { width: 2px; }
pin.audio { background: var(--cyan); border-color: #12524f; }
meter     { color: var(--cyan); }
";

const CONTRAST: &str = "\
/* Black, white and yellow, with larger text and thicker lines. */
:root {
  color-scheme: dark;
  accent-color: #ffd400;
}

window  { background: #000000; color: #ffffff; border: 2px solid #ffffff; font-size: 15px; }
toolbar { background: #000000; }
input   { background: #000000; }

button       { background: #1c1c1c; border: 1px solid #ffffff; }
button:hover { background: #333333; border: 2px solid #ffd400; }

canvas     { background: #000000; }
grid       { color: #3d3d3d; }
grid.major { color: #8a8a8a; }

node          { background: #000000; border: 2px solid #ffffff; }
node:selected { border-color: #ffd400; }

wire { width: 4px; }
pin  { width: 14px; }
";

/// Name and sheet of every built-in theme.
pub const BUILT_IN: &[(&str, &str)] = &[
    (DEFAULT, SYSTEM),
    (ZIG_DARKS, ZIG_DARK),
    ("Light", LIGHT),
    ("Midnight", MIDNIGHT),
    ("High Contrast", CONTRAST),
];

pub fn built_in(name: &str) -> Option<&'static str> {
    BUILT_IN
        .iter()
        .find(|(built, _)| built.eq_ignore_ascii_case(name))
        .map(|(_, css)| *css)
}

/// A theme name that is also a safe file name, or `None`.
///
/// Names arrive from imported files too, so nothing that could leave the
/// themes directory is allowed.
pub fn valid_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let safe = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')');
    let device = {
        let upper = name.to_ascii_uppercase();
        matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (upper.len() == 4
                && (upper.starts_with("COM") || upper.starts_with("LPT"))
                && upper.ends_with(|c: char| c.is_ascii_digit()))
    };
    (!name.is_empty() && name.chars().count() <= MAX_NAME && name.chars().all(safe) && !device)
        .then_some(name)
}

/// Keeps the usable characters of a file name taken from outside.
pub fn name_from(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')'))
        .take(MAX_NAME)
        .collect();
    valid_name(&kept).unwrap_or("Theme").to_owned()
}

/// The user's themes in one directory.
pub struct Library {
    directory: PathBuf,
}

impl Library {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    fn path(&self, name: &str) -> io::Result<PathBuf> {
        valid_name(name)
            .map(|name| self.directory.join(format!("{name}.css")))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("'{name}' cannot be used as a theme name"),
                )
            })
    }

    /// Names of the user's themes, sorted. Built-in names are left out.
    pub fn custom(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.directory) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("css"))
            })
            .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
            .filter(|name| valid_name(name) == Some(name) && built_in(name).is_none())
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    pub fn exists(&self, name: &str) -> bool {
        built_in(name).is_some() || self.path(name).is_ok_and(|path| path.is_file())
    }

    /// The sheet of a built-in or user theme.
    pub fn read(&self, name: &str) -> io::Result<String> {
        match built_in(name) {
            Some(css) => Ok(css.to_owned()),
            None => std::fs::read_to_string(self.path(name)?),
        }
    }

    /// Stores a user theme. Built-in names cannot be overwritten.
    pub fn write(&self, name: &str, css: &str) -> io::Result<()> {
        if built_in(name).is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("'{name}' is a built-in theme"),
            ));
        }
        let path = self.path(name)?;
        std::fs::create_dir_all(&self.directory)?;
        std::fs::write(path, css)
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        std::fs::remove_file(self.path(name)?)
    }

    /// When the file last changed, to pick up edits made in another editor.
    pub fn modified(&self, name: &str) -> Option<SystemTime> {
        if built_in(name).is_some() {
            return None;
        }
        std::fs::metadata(self.path(name).ok()?)
            .ok()?
            .modified()
            .ok()
    }

    /// `wanted`, or `wanted 2` and so on if it is taken.
    pub fn free_name(&self, wanted: &str) -> String {
        let base = name_from(wanted);
        let mut name = base.clone();
        let mut number = 2;
        while self.exists(&name) {
            let suffix = format!(" {number}");
            let keep = MAX_NAME.saturating_sub(suffix.chars().count());
            name = base.chars().take(keep).collect::<String>() + &suffix;
            number += 1;
        }
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::parse;

    #[test]
    fn built_in_themes_have_no_mistakes() {
        for (name, css) in BUILT_IN {
            let (_, problems) = parse(css);
            assert_eq!(problems, [], "{name}");
        }
    }

    #[test]
    fn names_cannot_leave_the_directory() {
        for name in ["", "  ", "../x", "a/b", "a\\b", "x.css", "CON", "lpt1"] {
            assert_eq!(valid_name(name), None, "{name}");
        }
        assert_eq!(valid_name(" Моя тема (2) "), Some("Моя тема (2)"));
        assert_eq!(name_from("../my.theme"), "mytheme");
    }

    #[test]
    fn user_themes_are_listed_and_built_ins_are_protected() {
        let directory = std::env::temp_dir().join(format!("zs-themes-{}", std::process::id()));
        let library = Library::new(directory.clone());
        assert!(library.custom().is_empty());
        assert!(library.write("Light", "x {}").is_err());
        library.write("Mine", "window {}").expect("write");
        assert_eq!(library.custom(), ["Mine"]);
        assert_eq!(library.free_name("Mine"), "Mine 2");
        assert_eq!(library.free_name("Light"), "Light 2");
        library.remove("Mine").expect("remove");
        assert!(library.custom().is_empty());
        let _ = std::fs::remove_dir_all(directory);
    }
}
