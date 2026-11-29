//! A todo's "when", and the small date helpers everything else uses.

use chrono::{Datelike, Days, Months, NaiveDate};

/// When a todo is for. A todo without one is "someday".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum When {
    /// A day: `@day:2026-12-01`.
    Day(NaiveDate),
    /// The week containing this date: `@week:2026-11-30`. The tag is normally the
    /// Monday, but any day counts as the week it falls in.
    Week(NaiveDate),
    /// A month: `@month:2026-12`. Always stored as the 1st of the month.
    Month(NaiveDate),
    /// A deadline: `@by:2026-12-13`.
    By(NaiveDate),
}

impl When {
    /// The tag as it's written in the file.
    pub fn tag(&self) -> String {
        match self {
            When::Day(d) => format!("@day:{}", ymd(*d)),
            When::Week(d) => format!("@week:{}", ymd(*d)),
            When::Month(d) => format!("@month:{:04}-{:02}", d.year(), d.month()),
            When::By(d) => format!("@by:{}", ymd(*d)),
        }
    }
}

/// The choices in the app's add and "Move to" menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Today,
    Tomorrow,
    ThisWeek,
    NextWeek,
    ThisMonth,
    NextMonth,
    By(NaiveDate),
    Someday,
}

impl Choice {
    /// The menu choices that don't need a date picked.
    pub const SIMPLE: [Choice; 7] = [
        Choice::Today,
        Choice::Tomorrow,
        Choice::ThisWeek,
        Choice::NextWeek,
        Choice::ThisMonth,
        Choice::NextMonth,
        Choice::Someday,
    ];

    /// Turns the choice into a real date, using today's date.
    pub fn when(self, today: NaiveDate) -> Option<When> {
        match self {
            Choice::Today => Some(When::Day(today)),
            Choice::Tomorrow => Some(When::Day(today + Days::new(1))),
            Choice::ThisWeek => Some(When::Week(week_start(today))),
            Choice::NextWeek => Some(When::Week(week_start(today) + Days::new(7))),
            Choice::ThisMonth => Some(When::Month(month_start(today))),
            Choice::NextMonth => Some(When::Month(month_start(today) + Months::new(1))),
            Choice::By(date) => Some(When::By(date)),
            Choice::Someday => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Choice::Today => "Today",
            Choice::Tomorrow => "Tomorrow",
            Choice::ThisWeek => "This Week",
            Choice::NextWeek => "Next Week",
            Choice::ThisMonth => "This Month",
            Choice::NextMonth => "Next Month",
            Choice::By(_) => "By a Date…",
            Choice::Someday => "Someday",
        }
    }
}

/// The Monday of the ISO week containing `date`.
pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - Days::new(date.weekday().num_days_from_monday() as u64)
}

/// The 1st of the month containing `date`.
pub fn month_start(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("every month has a 1st")
}

/// `2026-12-01`
pub fn ymd(date: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// Reads exactly `YYYY-MM-DD`, and only real dates.
pub fn parse_ymd(text: &str) -> Option<NaiveDate> {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    NaiveDate::from_ymd_opt(
        number(&text[0..4])? as i32,
        number(&text[5..7])?,
        number(&text[8..10])?,
    )
}

/// Reads exactly `YYYY-MM`, returning the 1st of that month.
pub fn parse_ym(text: &str) -> Option<NaiveDate> {
    let b = text.as_bytes();
    if b.len() != 7 || b[4] != b'-' {
        return None;
    }
    NaiveDate::from_ymd_opt(number(&text[0..4])? as i32, number(&text[5..7])?, 1)
}

fn number(digits: &str) -> Option<u32> {
    if digits.bytes().all(|c| c.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// `Fri`
pub fn weekday_short(date: NaiveDate) -> String {
    date.format("%a").to_string()
}

/// `3 Nov`, or `3 Nov 2025` when it isn't this year.
pub fn short_date(date: NaiveDate, today: NaiveDate) -> String {
    if date.year() == today.year() {
        date.format("%-d %b").to_string()
    } else {
        date.format("%-d %b %Y").to_string()
    }
}

/// `Tue 1 Dec`, or `Fri 1 Jan 2027` when it isn't this year.
pub fn day_heading(date: NaiveDate, today: NaiveDate) -> String {
    format!("{} {}", weekday_short(date), short_date(date, today))
}

/// `November`, or `November 2025` when it isn't this year.
pub fn month_name(month: NaiveDate, today: NaiveDate) -> String {
    if month.year() == today.year() {
        month.format("%B").to_string()
    } else {
        month.format("%B %Y").to_string()
    }
}

/// Whole days from `from` to `to` (negative if `to` is earlier).
pub fn days_between(from: NaiveDate, to: NaiveDate) -> i64 {
    to.signed_duration_since(from).num_days()
}
