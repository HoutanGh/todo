//! The list as the app sees it: the file's lines, today's date, the screens
//! worked out from them, and undo.

use std::io;
use std::path::PathBuf;
use std::time::Instant;

use chrono::Timelike;
use todo_core::{
    Change, Document, NaiveDate, NaiveDateTime, NaiveTime, NotFound, Screens, Section, Todo,
    all_tags,
    screens,
};

use crate::watch::Loaded;

pub struct Store {
    path: PathBuf,
    doc: Document,
    pub todos: Vec<Todo>,
    /// What each screen shows.
    pub screens: Screens,
    /// Every tag on the list, sorted.
    pub tags: Vec<String>,
    /// The tag whose page is open, if one is.
    pub filter: Option<String>,
    /// That tag's page: all its todos.
    pub tag_page: Vec<Section>,
    pub today: NaiveDate,
    /// The time now, to the minute.
    pub time: NaiveTime,
    /// False until the first read finishes.
    pub loaded: bool,
    /// Shown instead of the list, e.g. when the file can't be read.
    pub problem: Option<String>,
    /// A short message at the bottom of the window, and when it appeared.
    pub message: Option<(String, Instant)>,
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl Store {
    pub fn new(path: PathBuf, now: NaiveDateTime) -> Self {
        Store {
            path,
            doc: Document::default(),
            todos: Vec::new(),
            screens: Screens::default(),
            tags: Vec::new(),
            filter: None,
            tag_page: Vec::new(),
            today: now.date(),
            time: to_the_minute(now),
            loaded: false,
            problem: None,
            message: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Takes in a fresh read of the file.
    pub fn loaded(&mut self, loaded: Loaded) {
        self.loaded = true;
        match loaded {
            Loaded::Text(text) => {
                self.problem = None;
                // Skip reloads that are only our own writes.
                if text != self.doc.text() {
                    self.set_doc(Document::parse(&text));
                }
            }
            Loaded::Missing => {
                self.problem = None;
                self.set_doc(Document::default());
            }
            Loaded::Failed(error) => self.problem = Some(format!("Can't read todos.md: {error}")),
        }
    }

    /// Keeps the date and time up to date. The screens change at midnight, and
    /// when a block of time ends.
    pub fn set_now(&mut self, now: NaiveDateTime) {
        let time = to_the_minute(now);
        if now.date() != self.today || time != self.time {
            self.today = now.date();
            self.time = time;
            self.refresh();
        }
    }

    /// Makes a change the person asked for.
    pub fn change(&mut self, change: Change) {
        if let Some(undo) = self.write(&change, "That todo changed, try again") {
            self.undo.push(undo);
            self.redo.clear();
        }
    }

    pub fn undo(&mut self) {
        if let Some(change) = self.undo.pop()
            && let Some(redo) = self.write(&change, "Can't undo: that todo has changed since")
        {
            self.redo.push(redo);
        }
    }

    pub fn redo(&mut self) {
        if let Some(change) = self.redo.pop()
            && let Some(undo) = self.write(&change, "Can't redo: that todo has changed since")
        {
            self.undo.push(undo);
        }
    }

    pub fn say(&mut self, message: impl Into<String>) {
        self.message = Some((message.into(), Instant::now()));
    }

    /// Re-reads the file, applies the change and saves. Returns the change that
    /// undoes it, or `None` (with a message) if it couldn't be done.
    fn write(&mut self, change: &Change, not_found: &str) -> Option<Change> {
        let current = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                self.say(format!("Couldn't read todos.md: {e}"));
                return None;
            }
        };
        let mut doc = Document::parse(&current);
        match doc.apply(change) {
            // Nothing changed, like a todo dropped back where it was.
            Ok(_) if doc.text() == current => {
                self.set_doc(doc);
                None
            }
            Ok(undo) => match save(&self.path, &doc.text()) {
                Ok(()) => {
                    self.set_doc(doc);
                    Some(undo)
                }
                Err(e) => {
                    self.say(format!("Couldn't save todos.md: {e}"));
                    None
                }
            },
            Err(NotFound) => {
                self.set_doc(Document::parse(&current));
                self.say(not_found);
                None
            }
        }
    }

    fn set_doc(&mut self, doc: Document) {
        self.todos = doc.todos();
        self.doc = doc;
        self.refresh();
    }

    /// Opens a tag's page, or closes it.
    pub fn set_filter(&mut self, filter: Option<String>) {
        if self.filter != filter {
            self.filter = filter;
            self.refresh();
        }
    }

    fn refresh(&mut self) {
        self.tags = all_tags(&self.todos);
        self.screens = screens(&self.todos, self.today.and_time(self.time));
        self.tag_page = match &self.filter {
            Some(tag) => self.screens.tag_page(&self.todos, tag),
            None => Vec::new(),
        };
    }
}

fn to_the_minute(now: NaiveDateTime) -> NaiveTime {
    NaiveTime::from_hms_opt(now.hour(), now.minute(), 0).expect("valid time")
}

/// Writes a hidden temporary file next to the list, then renames it over the
/// list, so nobody ever reads a half-written file.
fn save(path: &std::path::Path, text: &str) -> io::Result<()> {
    let temp = path.with_file_name(".todos.md.tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path)
}
