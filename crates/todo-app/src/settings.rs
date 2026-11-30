//! The app's own settings: appearance, theme, tone and whether the sidebar
//! shows. Kept
//! apart from the list, in `~/Library/Application Support/Todo/settings.txt`,
//! or in the `TODO_DIR` folder while working on the app.

use std::path::PathBuf;

use crate::theme::{Appearance, Look, ThemeName, Tone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub look: Look,
    pub sidebar: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            look: Look::default(),
            sidebar: true,
        }
    }
}

impl Settings {
    /// The saved settings, or the defaults for anything missing or unreadable.
    pub fn load() -> Self {
        let mut settings = Settings::default();
        let Some(text) = path().and_then(|path| std::fs::read_to_string(path).ok()) else {
            return settings;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match (key.trim(), value.trim()) {
                ("appearance", value) => {
                    if let Some(appearance) = Appearance::from_key(value) {
                        settings.look.appearance = appearance;
                    }
                }
                ("theme", value) => {
                    if let Some(theme) = ThemeName::from_key(value) {
                        settings.look.theme = theme;
                    }
                }
                ("tone", value) => {
                    if let Some(tone) = Tone::from_key(value) {
                        settings.look.tone = tone;
                    }
                }
                ("sidebar", "shown") => settings.sidebar = true,
                ("sidebar", "hidden") => settings.sidebar = false,
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self) {
        let Some(path) = path() else {
            return;
        };
        let text = format!(
            "appearance = {}\ntheme = {}\ntone = {}\nsidebar = {}\n",
            self.look.appearance.key(),
            self.look.theme.key(),
            self.look.tone.key(),
            if self.sidebar { "shown" } else { "hidden" },
        );
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text));
        if let Err(e) = result {
            eprintln!("Couldn't save settings to {}: {e}", path.display());
        }
    }
}

fn path() -> Option<PathBuf> {
    match std::env::var_os("TODO_DIR") {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir).join(".todo-settings.txt")),
        _ => std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join("Library/Application Support/Todo/settings.txt")),
    }
}
