//! The todo list's file format and date rules, with no UI.
//!
//! - [`Document`] reads `todos.md` and applies [`Change`]s to it, keeping every
//!   line it doesn't change exactly as it was.
//! - [`screens`] works out what each screen shows, given today's date.

mod document;
mod view;
mod when;

pub use document::{Change, Document, NotFound, Todo, note_lines, todo_line};
pub use view::{Row, Screen, Screens, Section, SectionKind, screens};
pub use when::{Choice, When, day_heading, parse_ymd, short_date, week_start, ymd};

pub use chrono::NaiveDate;
