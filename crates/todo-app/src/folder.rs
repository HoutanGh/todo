//! The list folder: `iCloud Drive/Todo`, with its starter files.

use std::io;
use std::path::{Path, PathBuf};

/// The starter files, from the repo's `Templates/` folder. Installed only when
/// missing; never overwritten.
const STARTERS: [(&str, &str); 3] = [
    ("AGENTS.md", include_str!("../../../Templates/AGENTS.md")),
    ("CLAUDE.md", include_str!("../../../Templates/CLAUDE.md")),
    ("todos.md", include_str!("../../../Templates/todos.md")),
];

pub const LIST_FILE: &str = "todos.md";

/// Finds the list folder and makes sure it and its starter files exist.
/// `TODO_DIR` points the app somewhere else, for development.
pub fn prepare() -> Result<PathBuf, String> {
    let dir = match std::env::var_os("TODO_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => {
            let home = std::env::var_os("HOME").ok_or("Can't find your home folder.")?;
            let icloud = Path::new(&home).join("Library/Mobile Documents/com~apple~CloudDocs");
            if !icloud.is_dir() {
                return Err("iCloud Drive is turned off. Turn it on in System Settings, then open Todo again.".into());
            }
            icloud.join("Todo")
        }
    };
    install(&dir).map_err(|e| format!("Couldn't set up {}: {e}", dir.display()))?;
    Ok(dir)
}

fn install(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, contents) in STARTERS {
        let path = dir.join(name);
        // `create_new` never replaces a file that's already there.
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => io::Write::write_all(&mut file, contents.as_bytes())?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
