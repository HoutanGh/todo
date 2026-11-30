//! Times of day: a todo's time or block of time (`@at:09:00` or
//! `@at:09:00-11:00`), and reading times the way people type them.

use chrono::{NaiveTime, TimeDelta, Timelike};

/// When in the day a todo is planned: a start time, and maybe an end time.
/// Todos with the same slot on the same day make one block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Slot {
    pub start: NaiveTime,
    /// Always later than `start`.
    pub end: Option<NaiveTime>,
}

impl Slot {
    /// A slot, if the end (when there is one) is after the start.
    pub fn new(start: NaiveTime, end: Option<NaiveTime>) -> Option<Self> {
        match end {
            Some(end) if end <= start => None,
            _ => Some(Slot { start, end }),
        }
    }

    /// The tag as it's written in the file.
    pub fn tag(&self) -> String {
        match self.end {
            Some(end) => format!("@at:{}-{}", hh_mm(self.start), hh_mm(end)),
            None => format!("@at:{}", hh_mm(self.start)),
        }
    }

    /// When the block is over: its end, or an hour after a time with no end.
    pub fn over_at(&self) -> NaiveTime {
        self.end.unwrap_or_else(|| {
            let (time, wrapped) = self.start.overflowing_add_signed(TimeDelta::hours(1));
            if wrapped == 0 {
                time
            } else {
                NaiveTime::from_hms_opt(23, 59, 59).expect("valid time")
            }
        })
    }

    /// `9:00–11:00`, or `9:00 AM–11:00 AM`.
    pub fn label(&self, twelve_hour: bool) -> String {
        match self.end {
            Some(end) => format!(
                "{}–{}",
                clock(self.start, twelve_hour),
                clock(end, twelve_hour)
            ),
            None => clock(self.start, twelve_hour),
        }
    }
}

/// `9:00`, or `9:00 AM` on a Mac set to 12-hour time.
pub fn clock(time: NaiveTime, twelve_hour: bool) -> String {
    if twelve_hour {
        let hour = match time.hour() % 12 {
            0 => 12,
            h => h,
        };
        let half = if time.hour() < 12 { "AM" } else { "PM" };
        format!("{hour}:{:02} {half}", time.minute())
    } else {
        format!("{}:{:02}", time.hour(), time.minute())
    }
}

/// `09:00`, as in the file.
fn hh_mm(time: NaiveTime) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// Reads a tag's value: `09:00` or `09:00-11:00`, 24-hour.
pub fn parse_slot(text: &str) -> Option<Slot> {
    let (start, end) = match text.split_once('-') {
        Some((start, end)) => (start, Some(end)),
        None => (text, None),
    };
    let start = parse_hh_mm(start)?;
    let end = match end {
        Some(end) => Some(parse_hh_mm(end)?),
        None => None,
    };
    Slot::new(start, end)
}

/// `9:00` or `09:00`.
fn parse_hh_mm(text: &str) -> Option<NaiveTime> {
    let (hour, minute) = text.split_once(':')?;
    if !(1..=2).contains(&hour.len()) || minute.len() != 2 {
        return None;
    }
    NaiveTime::from_hms_opt(digits(hour)?, digits(minute)?, 0)
}

fn digits(text: &str) -> Option<u32> {
    if !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// A time or block of time typed on its own, as in the Set Time box:
/// "9", "9:30", "9.30", "2pm", "9-11", "9 to 11", "14:00–16:00".
pub fn typed_slot(text: &str) -> Option<Slot> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (slot, used) = leading_slot(&words, true)?;
    (used == words.len()).then_some(slot)
}

/// A time at the start of a new todo's text, like "9:30 Call the dentist" or
/// "9-11 Reply to Sam". Gives the time and the rest of the text. A lone
/// number isn't read as a time, so "2 eggs" stays as it is.
pub fn split_typed_slot(text: &str) -> Option<(Slot, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (slot, used) = leading_slot(&words, false)?;
    let rest = words[used..].join(" ");
    (!rest.is_empty()).then_some((slot, rest))
}

/// A typed time, before working out whether it's morning or afternoon.
#[derive(Clone, Copy)]
struct Typed {
    hour: u32,
    minute: u32,
    /// `Some(true)` for pm, `Some(false)` for am.
    pm: Option<bool>,
    has_minutes: bool,
    leading_zero: bool,
}

impl Typed {
    /// With am or pm it's exact. Without, 1:00 to 6:59 counts as the
    /// afternoon, as few todos are planned for 3 in the morning. A leading
    /// zero (`06:30`) keeps it as it is.
    fn hour24(self) -> u32 {
        match self.pm {
            Some(pm) => self.hour % 12 + if pm { 12 } else { 0 },
            None if !self.leading_zero && (1..=6).contains(&self.hour) => self.hour + 12,
            None => self.hour,
        }
    }

    fn time(self) -> Option<NaiveTime> {
        NaiveTime::from_hms_opt(self.hour24(), self.minute, 0)
    }
}

/// One typed time, like `9`, `9:30`, `9.30`, `09:30`, `9am`, `9:30pm`.
fn typed_time(word: &str) -> Option<Typed> {
    let word = word.to_lowercase();
    let (number, pm) = if let Some(n) = word.strip_suffix("am").or(word.strip_suffix("a.m.")) {
        (n, Some(false))
    } else if let Some(n) = word.strip_suffix("pm").or(word.strip_suffix("p.m.")) {
        (n, Some(true))
    } else {
        (word.as_str(), None)
    };
    let (hour, minute, has_minutes) = match number.split_once([':', '.']) {
        Some((hour, minute)) if minute.len() == 2 => (hour, digits(minute)?, true),
        Some(_) => return None,
        None => (number, 0, false),
    };
    if !(1..=2).contains(&hour.len()) {
        return None;
    }
    let typed = Typed {
        hour: digits(hour)?,
        minute,
        pm,
        has_minutes,
        leading_zero: hour.len() == 2 && hour.starts_with('0'),
    };
    let hour_ok = match pm {
        Some(_) => (1..=12).contains(&typed.hour),
        None => typed.hour <= 23,
    };
    (hour_ok && minute < 60).then_some(typed)
}

/// A time starting at `words[i]`, which may be followed by a separate "am"
/// or "pm". Returns how many words it used.
fn time_at(words: &[&str], i: usize) -> Option<(Typed, usize)> {
    let word = words.get(i)?;
    if let Some(next) = words.get(i + 1)
        && matches!(next.to_lowercase().as_str(), "am" | "pm" | "a.m." | "p.m.")
        && let Some(typed) = typed_time(&format!("{word}{next}"))
    {
        return Some((typed, 2));
    }
    Some((typed_time(word)?, 1))
}

/// A block of time from two typed times. An end without am or pm that would
/// come before the start is read as the afternoon: "10-2" is 10:00–14:00.
fn range(start: Typed, end: Typed) -> Option<Slot> {
    let mut start_hour = start.hour24();
    let mut end_hour = end.hour24();
    if end.pm.is_none() && end_hour * 60 + end.minute <= start_hour * 60 + start.minute {
        end_hour += 12;
    }
    // "9-11pm" means 21:00–23:00.
    if start.pm.is_none() && end.pm == Some(true) && start_hour < 12 && start_hour + 12 < end_hour {
        start_hour += 12;
    }
    Slot::new(
        NaiveTime::from_hms_opt(start_hour, start.minute, 0)?,
        Some(NaiveTime::from_hms_opt(end_hour, end.minute, 0)?),
    )
}

/// A time or block at the start of `words`, and how many words it used.
/// `bare` allows a lone number like "9" to count as a time.
fn leading_slot(words: &[&str], bare: bool) -> Option<(Slot, usize)> {
    let first = words.first()?;
    // "9-11" or "9am–11am", in one word.
    if let Some((a, b)) = first.split_once(['-', '–']) {
        return Some((range(typed_time(a)?, typed_time(b)?)?, 1));
    }
    let (start, used) = time_at(words, 0)?;
    // "9 - 11", "9 to 11".
    if let Some(separator) = words.get(used)
        && matches!(separator.to_lowercase().as_str(), "-" | "–" | "to")
        && let Some((end, end_used)) = time_at(words, used + 1)
    {
        return Some((range(start, end)?, used + 1 + end_used));
    }
    if !bare && start.pm.is_none() && !start.has_minutes {
        return None;
    }
    Some((Slot::new(start.time()?, None)?, used))
}
