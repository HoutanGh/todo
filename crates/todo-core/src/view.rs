//! The date rules: which screen and section each todo shows in, and its label.
//! Everything date-related lives here, worked out from today's date when the
//! list is shown. The file keeps the original dates.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};

use crate::document::Todo;
use crate::time::Slot;
use crate::when::{
    When, day_heading, days_between, month_name, month_start, short_date, week_start, weekday_short,
};

/// The four screens in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    Today,
    Upcoming,
    Someday,
    Done,
}

impl Screen {
    pub const ALL: [Screen; 4] = [
        Screen::Today,
        Screen::Upcoming,
        Screen::Someday,
        Screen::Done,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Screen::Today => "Today",
            Screen::Upcoming => "Upcoming",
            Screen::Someday => "Someday",
            Screen::Done => "Done",
        }
    }
}

/// Which section a row is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SectionKind {
    // Today screen, in this order: day todos left over from earlier days,
    // today's blocks of time (earliest first), today's other todos.
    Earlier,
    Block(Slot),
    Anytime,
    Due,
    ThisWeek,
    ThisMonth,
    // Upcoming screen: days, then weeks, then months.
    Day(NaiveDate),
    Week(NaiveDate),
    Month(NaiveDate),
    // Someday screen.
    Someday,
    // Done screen: newest first, then ones with no date.
    DoneOn(std::cmp::Reverse<NaiveDate>),
    DoneUndated,
}

impl SectionKind {
    pub fn screen(self) -> Screen {
        match self {
            SectionKind::Earlier
            | SectionKind::Block(_)
            | SectionKind::Anytime
            | SectionKind::Due
            | SectionKind::ThisWeek
            | SectionKind::ThisMonth => Screen::Today,
            SectionKind::Day(_) | SectionKind::Week(_) | SectionKind::Month(_) => Screen::Upcoming,
            SectionKind::Someday => Screen::Someday,
            SectionKind::DoneOn(_) | SectionKind::DoneUndated => Screen::Done,
        }
    }

    pub fn title(self, today: NaiveDate) -> String {
        match self {
            SectionKind::Earlier => "Earlier".into(),
            SectionKind::Block(slot) => slot.label(false),
            SectionKind::Anytime => "Anytime".into(),
            SectionKind::Due => "Due".into(),
            SectionKind::ThisWeek => "This week".into(),
            SectionKind::ThisMonth => "This month".into(),
            SectionKind::Day(date) if date == today + Days::new(1) => {
                format!("Tomorrow · {}", day_heading(date, today))
            }
            SectionKind::Day(date) => day_heading(date, today),
            SectionKind::Week(monday) if monday == week_start(today) + Days::new(7) => {
                "Next week".into()
            }
            SectionKind::Week(monday) => format!("Week of {}", short_date(monday, today)),
            SectionKind::Month(month) => month_name(month, today),
            SectionKind::Someday => "Someday".into(),
            SectionKind::DoneOn(std::cmp::Reverse(date)) if date == today => "Today".into(),
            SectionKind::DoneOn(std::cmp::Reverse(date)) if date + Days::new(1) == today => {
                "Yesterday".into()
            }
            SectionKind::DoneOn(std::cmp::Reverse(date)) => day_heading(date, today),
            SectionKind::DoneUndated => "Earlier".into(),
        }
    }
}

/// A row: which todo, and the label shown on its right, like "from Fri".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Index into the todos the screens were worked out from.
    pub todo: usize,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub kind: SectionKind,
    pub title: String,
    pub rows: Vec<Row>,
}

/// Every screen's sections. Empty sections are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screens {
    pub today: Vec<Section>,
    pub upcoming: Vec<Section>,
    pub someday: Vec<Section>,
    pub done: Vec<Section>,
}

impl Screens {
    pub fn get(&self, screen: Screen) -> &[Section] {
        match screen {
            Screen::Today => &self.today,
            Screen::Upcoming => &self.upcoming,
            Screen::Someday => &self.someday,
            Screen::Done => &self.done,
        }
    }

    /// Only the rows whose todo has the tag. Sections left empty are dropped.
    pub fn only_tag(mut self, todos: &[Todo], tag: &str) -> Screens {
        for list in [
            &mut self.today,
            &mut self.upcoming,
            &mut self.someday,
            &mut self.done,
        ] {
            for section in list.iter_mut() {
                section.rows.retain(|r| todos[r.todo].has_tag(tag));
            }
            list.retain(|s| !s.rows.is_empty());
        }
        self
    }

    /// A tag's own page: all its todos, under Today, then each later day, week
    /// and month, then Someday, then Done.
    pub fn tag_page(&self, todos: &[Todo], tag: &str) -> Vec<Section> {
        let only = self.clone().only_tag(todos, tag);
        let mut page = Vec::new();
        // Today's sections become one, with each todo's block or "from" as
        // its label.
        let today: Vec<Row> = only
            .today
            .iter()
            .flat_map(|s| {
                s.rows.iter().map(move |r| Row {
                    todo: r.todo,
                    label: r.label.clone().or_else(|| match s.kind {
                        SectionKind::Block(slot) => Some(slot.label(false)),
                        SectionKind::ThisWeek => Some("this week".into()),
                        SectionKind::ThisMonth => Some("this month".into()),
                        _ => None,
                    }),
                })
            })
            .collect();
        if !today.is_empty() {
            page.push(Section {
                kind: SectionKind::Anytime,
                title: "Today".into(),
                rows: today,
            });
        }
        page.extend(only.upcoming);
        page.extend(only.someday);
        let done: Vec<Row> = only.done.into_iter().flat_map(|s| s.rows).collect();
        if !done.is_empty() {
            page.push(Section {
                kind: SectionKind::DoneUndated,
                title: "Done".into(),
                rows: done,
            });
        }
        page
    }

    /// How many open todos a screen shows.
    pub fn open_count(&self, screen: Screen, todos: &[Todo]) -> usize {
        self.get(screen)
            .iter()
            .flat_map(|s| &s.rows)
            .filter(|r| !todos[r.todo].done)
            .count()
    }
}

/// Works out every screen from the todos (in file order) and the date and time
/// now.
pub fn screens(todos: &[Todo], now: NaiveDateTime) -> Screens {
    let today = now.date();
    let mut placed: Vec<(SectionKind, Row)> = Vec::new();

    for (index, todo) in todos.iter().enumerate() {
        // Open todos, and ones ticked off today, show where they belong.
        if !todo.done || todo.done_on == Some(today) {
            let (kind, label) = place(todo, today, now.time());
            placed.push((kind, Row { todo: index, label }));
        }
        if todo.done {
            let kind = match todo.done_on {
                Some(date) => SectionKind::DoneOn(std::cmp::Reverse(date)),
                None => SectionKind::DoneUndated,
            };
            placed.push((
                kind,
                Row {
                    todo: index,
                    label: None,
                },
            ));
        }
    }

    // Sections in order; rows keep file order, except Done, which is newest
    // first (later in the file counts as newer on the same day). On a later
    // day, todos with a time come first, earliest first.
    placed.sort_by_key(|(kind, row)| {
        let order = if kind.screen() == Screen::Done {
            usize::MAX - row.todo
        } else {
            row.todo
        };
        let time = match kind {
            SectionKind::Day(_) => (todos[row.todo].at.is_none(), todos[row.todo].at),
            _ => (false, None),
        };
        (*kind, time, order)
    });

    let mut result = Screens::default();
    for (kind, row) in placed {
        let list = match kind.screen() {
            Screen::Today => &mut result.today,
            Screen::Upcoming => &mut result.upcoming,
            Screen::Someday => &mut result.someday,
            Screen::Done => &mut result.done,
        };
        match list.last_mut() {
            Some(section) if section.kind == kind => section.rows.push(row),
            _ => list.push(Section {
                kind,
                title: kind.title(today),
                rows: vec![row],
            }),
        }
    }
    result
}

/// Where an open todo shows, and its label.
fn place(todo: &Todo, today: NaiveDate, time: NaiveTime) -> (SectionKind, Option<String>) {
    if todo.has_problem() {
        return (SectionKind::Someday, None);
    }
    match todo.when {
        None => (SectionKind::Someday, None),
        Some(When::Day(date)) if date > today => (SectionKind::Day(date), None),
        Some(When::Day(date)) if date < today => (SectionKind::Earlier, day_label(date, today)),
        Some(When::Day(_)) => match todo.at {
            Some(slot) => {
                let missed = !todo.done && slot.over_at() <= time;
                (SectionKind::Block(slot), missed.then(|| "not done".into()))
            }
            None => (SectionKind::Anytime, None),
        },
        Some(When::Week(date)) => {
            let monday = week_start(date);
            let this_monday = week_start(today);
            if monday > this_monday {
                (SectionKind::Week(monday), None)
            } else {
                (SectionKind::ThisWeek, week_label(monday, this_monday))
            }
        }
        Some(When::Month(date)) => {
            let month = month_start(date);
            if month > month_start(today) {
                (SectionKind::Month(month), None)
            } else if month < month_start(today) {
                (
                    SectionKind::ThisMonth,
                    Some(format!("from {}", month_name(month, today))),
                )
            } else {
                (SectionKind::ThisMonth, None)
            }
        }
        Some(When::By(date)) => (SectionKind::Due, Some(due_label(date, today))),
    }
}

/// "from Fri" within the last 6 days, "from 3 Nov" before that.
fn day_label(date: NaiveDate, today: NaiveDate) -> Option<String> {
    match days_between(date, today) {
        ..=0 => None,
        1..=6 => Some(format!("from {}", weekday_short(date))),
        _ => Some(format!("from {}", short_date(date, today))),
    }
}

/// "from last week", "from 2 weeks ago".
fn week_label(monday: NaiveDate, this_monday: NaiveDate) -> Option<String> {
    match days_between(monday, this_monday) / 7 {
        ..=0 => None,
        1 => Some("from last week".into()),
        weeks => Some(format!("from {weeks} weeks ago")),
    }
}

/// "4 days left", "due tomorrow", "due today", "1 day late", "2 days late".
fn due_label(date: NaiveDate, today: NaiveDate) -> String {
    match days_between(today, date) {
        2.. => format!("{} days left", days_between(today, date)),
        1 => "due tomorrow".into(),
        0 => "due today".into(),
        -1 => "1 day late".into(),
        late => format!("{} days late", -late),
    }
}
