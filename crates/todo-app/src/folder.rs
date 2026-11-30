//! The list folder: the repo the app was built from, so the list sits next to
//! the `AGENTS.md` that tells Claude and Codex how to change it.

use std::io;
use std::path::{Path, PathBuf};

pub const LIST_FILE: &str = "todos.md";

/// The repo's root, as it was when the app was built.
const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Finds the list folder and makes sure the list file exists.
/// `TODO_DIR` points the app somewhere else, for development.
pub fn prepare() -> Result<PathBuf, String> {
    let dir = match std::env::var_os("TODO_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => Path::new(REPO).canonicalize().map_err(|e| {
            format!(
                "Can't find the Todo folder at {REPO}: {e}. Rebuild the app if the folder moved."
            )
        })?,
    };
    create_list(&dir).map_err(|e| format!("Couldn't set up {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Makes an empty list if there isn't one. Never replaces a file that's there.
fn create_list(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(LIST_FILE))
    {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}
