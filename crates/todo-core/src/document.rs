//! Reading and changing `todos.md`.
//!
//! The file is kept as a list of lines. Lines the app doesn't change are written
//! back exactly as they were. Every change finds its todo by the line's text at
//! the moment it's applied, so an agent's edit a second earlier isn't lost.

use chrono::NaiveDate;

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
    pub done_on: Option<NaiveDate>,
    /// Its note, with the indentation taken off.
    pub note: Vec<String>,
    /// Its note lines exactly as they are in the file.
    pub raw_note: Vec<String>,
    /// Tags the app couldn't read, like `@day:2026-13-40`, or a second "when" tag.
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

    /// Ticks it off (today), or un-ticks it.
    pub fn toggle_done(&self, today: NaiveDate) -> Change {
        let line = if self.done {
            todo_line(false, &self.full_title(), self.when, None)
        } else {
            todo_line(true, &self.full_title(), self.when, Some(today))
        };
        self.replace_with(line, self.raw_note.clone())
    }

    /// Gives it a new "when" (or none). Unreadable tags are dropped, since the new
    /// "when" replaces them.
    pub fn move_to(&self, when: Option<When>) -> Change {
        let line = todo_line(self.done, &self.title, when, self.done_on);
        self.replace_with(line, self.raw_note.clone())
    }

    /// Changes its text and note.
    pub fn edit(&self, title: &str, note: &str) -> Change {
        let line = todo_line(self.done, title, self.when, self.done_on);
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
    pub fn add(title: &str, when: Option<When>) -> Change {
        Change::Insert {
            at: None,
            lines: vec![todo_line(false, title, when, None)],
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

/// Builds a todo's line: `- [x] Title @day:2026-12-01 done:2026-12-01`.
pub fn todo_line(
    done: bool,
    title: &str,
    when: Option<When>,
    done_on: Option<NaiveDate>,
) -> String {
    let mut line = String::from(if done { "- [x] " } else { "- [ ] " });
    line.push_str(&one_line(title));
    if let Some(when) = when {
        line.push(' ');
        line.push_str(&when.tag());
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
    done_on: Option<NaiveDate>,
    bad: Vec<String>,
}

/// Reads the tags off the end of a todo's text.
fn split_tags(text: &str) -> Tags {
    let text = text.trim_end_matches('\r').trim_end();
    let mut tags = Tags {
        title: String::new(),
        when: None,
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
    } else {
        token
            .strip_prefix("done:")
            .map(|value| parse_ymd(value).map(Tag::Done))
    }
}
