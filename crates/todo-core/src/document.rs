//! Reading and changing `todos.md`.
//!
//! The file is kept as a list of lines. Lines the app doesn't change are written
//! back exactly as they were. Every change finds its todo by the line's text at
//! the moment it's applied, so an agent's edit a second earlier isn't lost.

use chrono::NaiveDate;

use crate::time::{Slot, parse_slot};
use crate::when::{When, parse_ym, parse_ymd, ymd};

/// The whole file, as lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    /// The file split on `\n`. A file ending in a newline ends with an empty line.
    lines: Vec<String>,
}

/// One todo, read from the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Todo {
    /// Where its line is in the file.
    pub index: usize,
    /// Its line exactly as it is in the file.
    pub line: String,
    pub done: bool,
    /// The text, without the checkbox and tags.
    pub title: String,
    pub when: Option<When>,
    /// Its time or block of time in the day. It only counts on a day todo.
    pub at: Option<Slot>,
    pub done_on: Option<NaiveDate>,
    /// Its note, with the indentation taken off.
    pub note: Vec<String>,
    /// Its note lines exactly as they are in the file.
    pub raw_note: Vec<String>,
    /// Tags the app couldn't read, like `@day:2026-13-40`, or a second "when" or
    /// time tag.
    /// They're kept in the line; the todo shows in Someday with a warning.
    pub bad_tags: Vec<String>,
}

impl Todo {
    pub fn has_problem(&self) -> bool {
        !self.bad_tags.is_empty()
    }

    /// The title with any unreadable tags, so nothing is hidden.
    pub fn full_title(&self) -> String {
        let mut text = self.title.clone();
        for tag in &self.bad_tags {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(tag);
        }
        text
    }

    /// Its `#tags`, in lower case, in the order they're written, each once.
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = Vec::new();
        for word in self.title.split_whitespace() {
            if let Some(tag) = tag_name(word)
                && !tags.contains(&tag)
            {
                tags.push(tag);
            }
        }
        tags
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags().iter().any(|t| t == tag)
    }

    /// The title without its `#tags`, as it's shown in the list.
    pub fn plain_title(&self) -> String {
        let mut text = self
            .title
            .split_whitespace()
            .filter(|word| tag_name(word).is_none())
            .collect::<Vec<_>>()
            .join(" ");
        for tag in &self.bad_tags {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(tag);
        }
        text
    }

    /// Ticks it off (today), or un-ticks it.
    pub fn toggle_done(&self, today: NaiveDate) -> Change {
        let line = if self.done {
            todo_line(false, &self.full_title(), self.when, self.at, None)
        } else {
            todo_line(true, &self.full_title(), self.when, self.at, Some(today))
        };
        self.replace_with(line, self.raw_note.clone())
    }

    /// Gives it a new "when" (or none). Unreadable tags are dropped, since the new
    /// "when" replaces them. Its time is kept if it moves to another day.
    pub fn move_to(&self, when: Option<When>) -> Change {
        let at = match when {
            Some(When::Day(_)) => self.at,
            _ => None,
        };
        let line = todo_line(self.done, &self.title, when, at, self.done_on);
        self.replace_with(line, self.raw_note.clone())
    }

    /// Gives it a time or block of time, or takes its time away. A time means
    /// a day, so it becomes a todo for today, unless it's already for today
    /// or a later day.
    pub fn set_time(&self, at: Option<Slot>, today: NaiveDate) -> Change {
        let line = self.line_with_time(at, today);
        self.replace_with(line, self.raw_note.clone())
    }

    /// Moves it next to another todo in the file, which changes the order it
    /// shows in.
    pub fn place(&self, to: Place) -> Change {
        Change::Move {
            line: self.line.clone(),
            near: self.index,
            to,
        }
    }

    /// Gives it a time (or none) and moves it next to another todo: what
    /// dragging it into another block does.
    pub fn set_time_and_place(&self, at: Option<Slot>, today: NaiveDate, to: Place) -> Change {
        let line = self.line_with_time(at, today);
        Change::Many(vec![
            self.replace_with(line.clone(), self.raw_note.clone()),
            Change::Move {
                line,
                near: self.index,
                to,
            },
        ])
    }

    fn line_with_time(&self, at: Option<Slot>, today: NaiveDate) -> String {
        let when = match self.when {
            Some(When::Day(day)) if day >= today => When::Day(day),
            _ => When::Day(today),
        };
        todo_line(self.done, &self.title, Some(when), at, self.done_on)
    }

    /// Changes its text and note.
    pub fn edit(&self, title: &str, note: &str) -> Change {
        let line = todo_line(self.done, title, self.when, self.at, self.done_on);
        self.replace_with(line, note_lines(note))
    }

    /// Deletes it, with its note.
    pub fn delete(&self) -> Change {
        Change::Replace {
            line: self.line.clone(),
            near: self.index,
            with: Vec::new(),
        }
    }

    fn replace_with(&self, line: String, note: Vec<String>) -> Change {
        let mut with = vec![line];
        with.extend(note);
        Change::Replace {
            line: self.line.clone(),
            near: self.index,
            with,
        }
    }
}

/// A change to the file. Applying one gives back the change that undoes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Replace the todo whose line reads `line`, and its note, with `with`.
    /// An empty `with` deletes it. If several lines read the same, the one
    /// nearest `near` is used.
    Replace {
        line: String,
        near: usize,
        with: Vec<String>,
    },
    /// Insert lines at a position, or at the end of the list if `None`.
    Insert {
        at: Option<usize>,
        lines: Vec<String>,
    },
    /// Move the todo whose line reads `line`, with its note, to another place.
    Move {
        line: String,
        near: usize,
        to: Place,
    },
    /// Several changes, made one after another. If one can't be made, none are.
    Many(Vec<Change>),
}

/// Where a todo is moved to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Just before the todo whose line reads `line` (the one nearest `near`).
    Before { line: String, near: usize },
    /// Just after that todo and its note.
    After { line: String, near: usize },
    /// At a line number. Used to undo a move.
    At(usize),
}

impl Place {
    pub fn before(todo: &Todo) -> Self {
        Place::Before {
            line: todo.line.clone(),
            near: todo.index,
        }
    }

    pub fn after(todo: &Todo) -> Self {
        Place::After {
            line: todo.line.clone(),
            near: todo.index,
        }
    }
}

/// The todo a change was for isn't in the file any more (an agent changed or
/// removed it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFound;

impl std::fmt::Display for NotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("That todo changed, try again")
    }
}

impl std::error::Error for NotFound {}

impl Document {
    pub fn parse(text: &str) -> Self {
        Document {
            lines: text.split('\n').map(str::to_owned).collect(),
        }
    }

    /// The file's text. For a document that hasn't been changed, this is
    /// exactly the text it was read from.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// All todos, in file order.
    pub fn todos(&self) -> Vec<Todo> {
        let mut todos = Vec::new();
        let mut i = 0;
        while i < self.lines.len() {
            let line = &self.lines[i];
            let Some((done, rest)) = split_checkbox(line) else {
                i += 1;
                continue;
            };
            let end = self.block_end(i);
            let raw_note: Vec<String> = self.lines[i + 1..end].to_vec();
            let note = raw_note.iter().map(|l| l.trim().to_owned()).collect();
            let tags = split_tags(rest);
            todos.push(Todo {
                index: i,
                line: line.clone(),
                done,
                title: tags.title,
                when: tags.when,
                at: tags.at,
                done_on: tags.done_on,
                note,
                raw_note,
                bad_tags: tags.bad,
            });
            i = end;
        }
        todos
    }

    /// A change that adds a new todo at the end of the list.
    pub fn add(title: &str, when: Option<When>, at: Option<Slot>) -> Change {
        Change::Insert {
            at: None,
            lines: vec![todo_line(false, title, when, at, None)],
        }
    }

    /// Applies a change, returning the change that undoes it.
    pub fn apply(&mut self, change: &Change) -> Result<Change, NotFound> {
        match change {
            Change::Replace { line, near, with } => {
                let start = self.find(line, *near).ok_or(NotFound)?;
                let end = self.block_end(start);
                let old: Vec<String> = self
                    .lines
                    .splice(start..end, with.iter().cloned())
                    .collect();
                Ok(match with.first() {
                    Some(first) => Change::Replace {
                        line: first.clone(),
                        near: start,
                        with: old,
                    },
                    None => Change::Insert {
                        at: Some(start),
                        lines: old,
                    },
                })
            }
            Change::Insert { at, lines } => {
                let Some(first) = lines.first() else {
                    return Ok(Change::Insert {
                        at: *at,
                        lines: Vec::new(),
                    });
                };
                let index = match at {
                    Some(at) => (*at).min(self.last_insert_index()),
                    None => self.end_index(),
                };
                self.lines.splice(index..index, lines.iter().cloned());
                Ok(Change::Replace {
                    line: first.clone(),
                    near: index,
                    with: Vec::new(),
                })
            }
            Change::Move { line, near, to } => {
                let start = self.find(line, *near).ok_or(NotFound)?;
                let end = self.block_end(start);
                let block: Vec<String> = self.lines.drain(start..end).collect();
                // Line numbers past the removed lines have moved up.
                let shift = |n: usize| if n >= end { n - block.len() } else { n };
                let index = match to {
                    Place::Before { line, near } => self.find(line, shift(*near)),
                    Place::After { line, near } => {
                        self.find(line, shift(*near)).map(|i| self.block_end(i))
                    }
                    Place::At(at) => Some((*at).min(self.last_insert_index())),
                };
                let Some(index) = index else {
                    self.lines.splice(start..start, block);
                    return Err(NotFound);
                };
                let first = block[0].clone();
                self.lines.splice(index..index, block);
                Ok(Change::Move {
                    line: first,
                    near: index,
                    to: Place::At(start),
                })
            }
            Change::Many(changes) => {
                let mut undo = Vec::new();
                for change in changes {
                    match self.apply(change) {
                        Ok(inverse) => undo.push(inverse),
                        Err(NotFound) => {
                            for inverse in undo.iter().rev() {
                                self.apply(inverse).expect("undoing what was just done");
                            }
                            return Err(NotFound);
                        }
                    }
                }
                undo.reverse();
                Ok(Change::Many(undo))
            }
        }
    }

    /// The todo line reading `line` nearest to `near`.
    fn find(&self, line: &str, near: usize) -> Option<usize> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_str() == line && split_checkbox(l).is_some())
            .map(|(i, _)| i)
            .min_by_key(|i| i.abs_diff(near))
    }

    /// The index just past a todo's note lines.
    fn block_end(&self, start: usize) -> usize {
        let mut end = start + 1;
        while end < self.lines.len() && is_note_line(&self.lines[end]) {
            end += 1;
        }
        end
    }

    /// Where new todos go: after the last line that isn't blank. Makes sure the
    /// file will end with a newline.
    fn end_index(&mut self) -> usize {
        if self.lines.last().is_none_or(|l| !l.is_empty()) {
            self.lines.push(String::new());
        }
        let mut index = self.lines.len() - 1;
        while index > 0 && self.lines[index - 1].trim().is_empty() {
            index -= 1;
        }
        index
    }

    /// The furthest a line can be inserted while keeping the file's final newline.
    fn last_insert_index(&self) -> usize {
        match self.lines.last() {
            Some(last) if last.is_empty() => self.lines.len() - 1,
            _ => self.lines.len(),
        }
    }
}

/// Builds a todo's line: `- [x] Title @day:2026-12-01 @at:09:00 done:2026-12-01`.
pub fn todo_line(
    done: bool,
    title: &str,
    when: Option<When>,
    at: Option<Slot>,
    done_on: Option<NaiveDate>,
) -> String {
    let mut line = String::from(if done { "- [x] " } else { "- [ ] " });
    line.push_str(&one_line(title));
    if let Some(when) = when {
        line.push(' ');
        line.push_str(&when.tag());
    }
    if let Some(at) = at {
        line.push(' ');
        line.push_str(&at.tag());
    }
    if let (true, Some(date)) = (done, done_on) {
        line.push_str(" done:");
        line.push_str(&ymd(date));
    }
    line
}

/// Turns typed note text into indented note lines. Blank lines are dropped,
/// since a blank line would end the note.
pub fn note_lines(note: &str) -> Vec<String> {
    note.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| format!("    {l}"))
        .collect()
}

/// A word like `#kanhwa` or `#side-project`: a `#`, a letter, then letters,
/// digits, `-` or `_`. Gives the tag in lower case, without the `#`. `#3` isn't
/// a tag.
pub fn tag_name(word: &str) -> Option<String> {
    let name = word.strip_prefix('#')?;
    let mut chars = name.chars();
    let first = chars.next()?;
    let ok = first.is_alphabetic() && chars.all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    ok.then(|| name.to_lowercase())
}

/// Every tag on the todos, sorted.
pub fn all_tags(todos: &[Todo]) -> Vec<String> {
    let mut tags: Vec<String> = todos.iter().flat_map(Todo::tags).collect();
    tags.sort();
    tags.dedup();
    tags
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `- [ ] rest` or `- [x] rest`.
fn split_checkbox(line: &str) -> Option<(bool, &str)> {
    if let Some(rest) = line.strip_prefix("- [ ] ") {
        Some((false, rest))
    } else if let Some(rest) = line
        .strip_prefix("- [x] ")
        .or_else(|| line.strip_prefix("- [X] "))
    {
        Some((true, rest))
    } else {
        None
    }
}

/// An indented line that isn't blank.
fn is_note_line(line: &str) -> bool {
    line.starts_with([' ', '\t']) && !line.trim().is_empty()
}

struct Tags {
    title: String,
    when: Option<When>,
    at: Option<Slot>,
    done_on: Option<NaiveDate>,
    bad: Vec<String>,
}

/// Reads the tags off the end of a todo's text.
fn split_tags(text: &str) -> Tags {
    let text = text.trim_end_matches('\r').trim_end();
    let mut tags = Tags {
        title: String::new(),
        when: None,
        at: None,
        done_on: None,
        bad: Vec::new(),
    };
    let mut end = text.len();
    loop {
        let head = &text[..end];
        let start = head.rfind([' ', '\t']).map_or(0, |i| i + 1);
        let token = &head[start..];
        let Some(read) = read_tag(token) else { break };
        match read {
            Some(Tag::When(when)) if tags.when.is_none() => tags.when = Some(when),
            Some(Tag::At(slot)) if tags.at.is_none() => tags.at = Some(slot),
            Some(Tag::Done(date)) if tags.done_on.is_none() => tags.done_on = Some(date),
            _ => tags.bad.insert(0, token.to_owned()),
        }
        end = head[..start].trim_end().len();
        if start == 0 {
            break;
        }
    }
    tags.title = text[..end].to_owned();
    tags
}

enum Tag {
    When(When),
    At(Slot),
    Done(NaiveDate),
}

/// `None` if the token isn't a tag at all; `Some(None)` if it's a tag the app
/// can't read.
fn read_tag(token: &str) -> Option<Option<Tag>> {
    if let Some(value) = token.strip_prefix("@day:") {
        Some(parse_ymd(value).map(|d| Tag::When(When::Day(d))))
    } else if let Some(value) = token.strip_prefix("@week:") {
        Some(parse_ymd(value).map(|d| Tag::When(When::Week(d))))
    } else if let Some(value) = token.strip_prefix("@month:") {
        Some(parse_ym(value).map(|d| Tag::When(When::Month(d))))
    } else if let Some(value) = token.strip_prefix("@by:") {
        Some(parse_ymd(value).map(|d| Tag::When(When::By(d))))
    } else if let Some(value) = token.strip_prefix("@at:") {
        Some(parse_slot(value).map(Tag::At))
    } else {
        token
            .strip_prefix("done:")
            .map(|value| parse_ymd(value).map(Tag::Done))
    }
}
