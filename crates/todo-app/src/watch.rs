//! Noticing changes to `todos.md`.
//!
//! Watches the folder rather than the file, because agents and editors often
//! save by replacing the file. Reads happen on a background thread, so a slow
//! iCloud download never freezes the window.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

/// How long to wait after a change before reading, so a burst of events turns
/// into one reload.
const SETTLE: Duration = Duration::from_millis(200);

/// What a read of the file found.
#[derive(Debug)]
pub enum Loaded {
    Text(String),
    Missing,
    Failed(String),
}

pub struct FileWatch {
    pub loaded: Receiver<Loaded>,
    /// Send `()` to ask for a fresh read, e.g. when the window comes to the front.
    pub reread: Sender<()>,
    _watcher: Option<RecommendedWatcher>,
}

pub fn start(dir: PathBuf, file: PathBuf, ctx: eframe::egui::Context) -> FileWatch {
    let (loaded_tx, loaded) = mpsc::channel();
    let (reread, poke) = mpsc::channel::<()>();

    let events = reread.clone();
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok() {
            let _ = events.send(());
        }
    })
    .and_then(|mut watcher| {
        watcher
            .watch(&dir, RecursiveMode::NonRecursive)
            .map(|()| watcher)
    });
    let watcher = match watcher {
        Ok(watcher) => Some(watcher),
        Err(e) => {
            eprintln!("Not watching {}: {e}", dir.display());
            None
        }
    };

    std::thread::Builder::new()
        .name("todo-file-watch".into())
        .spawn(move || {
            let mut last: Option<String> = None;
            let mut first = true;
            loop {
                if !first {
                    // Wait for a change, then for things to settle.
                    if poke.recv().is_err() {
                        return;
                    }
                    loop {
                        match poke.recv_timeout(SETTLE) {
                            Ok(()) => continue,
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }
                }
                first = false;

                let result = match std::fs::read_to_string(&file) {
                    Ok(text) => Loaded::Text(text),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Missing,
                    Err(e) => Loaded::Failed(e.to_string()),
                };
                // Skip reads that found nothing new.
                if let Loaded::Text(text) = &result {
                    if last.as_ref() == Some(text) {
                        continue;
                    }
                    last = Some(text.clone());
                } else {
                    last = None;
                }
                if loaded_tx.send(result).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        })
        .expect("can start a thread");

    FileWatch {
        loaded,
        reread,
        _watcher: watcher,
    }
}
