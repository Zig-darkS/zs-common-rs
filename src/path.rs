//! How paths are shown to people.

use std::path::Path;

/// The path with forward slashes, which Windows accepts too.
pub fn slashes(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}
