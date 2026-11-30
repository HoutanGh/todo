//! Times and blocks of time in the day, and changing the order of todos.

use todo_core::{
    Change, Document, NaiveDate, NaiveTime, NotFound, Place, Screen, Slot, Todo, When, clock,
    screens, split_typed_slot, typed_slot,
};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn today() -> NaiveDate {
    date(2026, 11, 30)
}

fn t(text: &str) -> NaiveTime {
    NaiveTime::parse_from_str(text, "%H:%M").unwrap()
}

fn slot(start: &str, end: Option<&str>) -> Slot {
    Slot::new(t(start), end.map(t)).unwrap()
}

fn todo(text: &str, title: &str) -> Todo {
    Document::parse(text)
        .todos()
        .into_iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no todo {title:?}"))
}

/// Applies a change, checks the undo puts the file back byte for byte, and
/// returns the changed text.
fn apply_and_undo(text: &str, change: &Change) -> String {
    let mut doc = Document::parse(text);
    let undo = doc.apply(change).expect("change applies");
    let changed = doc.text();
    doc.apply(&undo).expect("undo applies");
    assert_eq!(doc.text(), text, "undo restores the file");
    changed
}

#[test]
fn reads_and_writes_time_tags() {
    let text = "\
- [ ] Reply to Sam @day:2026-11-30 @at:09:00-11:00
- [ ] Gym @at:11:00 @day:2026-11-30
- [x] Call @day:2026-11-30 @at:9:30 done:2026-11-30
";
    assert_eq!(Document::parse(text).text(), text, "round trip");
    let todos = Document::parse(text).todos();
    assert_eq!(todos[0].title, "Reply to Sam");
    assert_eq!(todos[0].at, Some(slot("09:00", Some("11:00"))));
    assert_eq!(todos[1].at, Some(slot("11:00", None)));
    assert_eq!(todos[1].when, Some(When::Day(today())));
    assert_eq!(todos[2].at, Some(slot("09:30", None)));
    assert!(todos.iter().all(|t| !t.has_problem()));

    // Ticking off keeps the time, written in the usual order.
    assert_eq!(
        apply_and_undo(text, &todos[1].toggle_done(today())),
        text.replace(
            "- [ ] Gym @at:11:00 @day:2026-11-30",
            "- [x] Gym @day:2026-11-30 @at:11:00 done:2026-11-30"
        )
    );
}

#[test]
fn unreadable_times_are_flagged() {
    let todos = Document::parse(
        "- [ ] Late @day:2026-11-30 @at:25:00\n- [ ] Backwards @day:2026-11-30 @at:11:00-09:00\n- [ ] Two @day:2026-11-30 @at:09:00 @at:10:00\n- [ ] Words @day:2026-11-30 @at:nine\n",
    )
    .todos();
    assert_eq!(todos[0].bad_tags, vec!["@at:25:00"]);
    assert_eq!(todos[1].bad_tags, vec!["@at:11:00-09:00"]);
    assert_eq!(todos[2].bad_tags, vec!["@at:09:00"]);
    assert_eq!(todos[2].at, Some(slot("10:00", None)));
    assert_eq!(todos[3].bad_tags, vec!["@at:nine"]);
}

#[test]
fn reads_typed_times() {
    let cases = [
        ("9", Some(("09:00", None))),
        ("9:30", Some(("09:30", None))),
        ("9.30", Some(("09:30", None))),
        ("09:30", Some(("09:30", None))),
        ("14:00", Some(("14:00", None))),
        ("9am", Some(("09:00", None))),
        ("9 am", Some(("09:00", None))),
        ("12am", Some(("00:00", None))),
        ("12pm", Some(("12:00", None))),
        ("2pm", Some(("14:00", None))),
        ("2:30PM", Some(("14:30", None))),
        // Without am or pm, 1 to 6 is the afternoon, unless it has a leading zero.
        ("3", Some(("15:00", None))),
        ("06:30", Some(("06:30", None))),
        ("7", Some(("07:00", None))),
        ("9-11", Some(("09:00", Some("11:00")))),
        ("9 - 11", Some(("09:00", Some("11:00")))),
        ("9 to 11", Some(("09:00", Some("11:00")))),
        ("9–11", Some(("09:00", Some("11:00")))),
        ("9:30-11", Some(("09:30", Some("11:00")))),
        ("14:00-16:00", Some(("14:00", Some("16:00")))),
        ("2-4", Some(("14:00", Some("16:00")))),
        ("9-5", Some(("09:00", Some("17:00")))),
        ("10-2", Some(("10:00", Some("14:00")))),
        ("11-1", Some(("11:00", Some("13:00")))),
        ("2pm-4pm", Some(("14:00", Some("16:00")))),
        ("2pm to 4", Some(("14:00", Some("16:00")))),
        ("9-11pm", Some(("21:00", Some("23:00")))),
        ("10pm-11", Some(("22:00", Some("23:00")))),
        ("", None),
        ("nine", None),
        ("25:00", None),
        ("9:7", None),
        ("13pm", None),
        ("11am-11am", None),
        ("9 to", None),
    ];
    for (text, expected) in cases {
        let expected = expected.map(|(start, end)| slot(start, end));
        assert_eq!(typed_slot(text), expected, "reading {text:?}");
    }
}

#[test]
fn reads_a_time_at_the_start_of_a_new_todo() {
    let cases = [
        (
            "9:30 Call the dentist",
            Some(("09:30", None, "Call the dentist")),
        ),
        (
            "9-11 Reply to Sam",
            Some(("09:00", Some("11:00"), "Reply to Sam")),
        ),
        (
            "9 to 11 reply to Sam",
            Some(("09:00", Some("11:00"), "reply to Sam")),
        ),
        ("2pm gym", Some(("14:00", None, "gym"))),
        ("9 am gym", Some(("09:00", None, "gym"))),
        // A lone number isn't a time.
        ("2 eggs", None),
        ("9 to do the washing", None),
        ("re-read the book", None),
        ("Call at 9:30", None),
        // Just a time is a todo's title, not a time.
        ("9:30", None),
    ];
    for (text, expected) in cases {
        let expected = expected.map(|(start, end, rest)| (slot(start, end), rest.to_owned()));
        assert_eq!(split_typed_slot(text), expected, "reading {text:?}");
    }
}

#[test]
fn shows_times_both_ways() {
    assert_eq!(clock(t("09:00"), false), "9:00");
    assert_eq!(clock(t("14:30"), false), "14:30");
    assert_eq!(clock(t("00:15"), true), "12:15 AM");
    assert_eq!(clock(t("12:00"), true), "12:00 PM");
    assert_eq!(clock(t("14:30"), true), "2:30 PM");
    assert_eq!(slot("09:00", Some("11:00")).label(false), "9:00–11:00");
    assert_eq!(slot("09:00", None).tag(), "@at:09:00");
    assert_eq!(slot("09:00", Some("11:30")).tag(), "@at:09:00-11:30");
}

/// Each section of Today as (title, [(todo title, label)]), at a time of day.
fn today_at(text: &str, time: &str) -> Vec<(String, Vec<(String, String)>)> {
    let todos = Document::parse(text).todos();
    screens(&todos, today().and_time(t(time)))
        .get(Screen::Today)
        .iter()
        .map(|section| {
            let rows = section
                .rows
                .iter()
                .map(|row| {
                    (
                        todos[row.todo].title.clone(),
                        row.label.clone().unwrap_or_default(),
                    )
                })
                .collect();
            (section.title.clone(), rows)
        })
        .collect()
}

fn s(section: &str, rows: &[(&str, &str)]) -> (String, Vec<(String, String)>) {
    (
        section.into(),
        rows.iter()
            .map(|(t, l)| (t.to_string(), l.to_string()))
            .collect(),
    )
}

const DAY: &str = "\
- [ ] Write report @day:2026-11-30 @at:14:00-16:00
- [ ] Reply to Sam @day:2026-11-30 @at:09:00-11:00
- [ ] Clean the car @day:2026-11-30
- [ ] Gym @day:2026-11-30 @at:11:00-12:00
- [x] Call the dentist @day:2026-11-30 @at:09:00-11:00 done:2026-11-30
- [ ] Insurance forms @day:2026-11-30 @at:09:00-11:00
- [ ] Left from Friday @day:2026-11-27 @at:09:00
- [ ] Clean the car again @week:2026-11-30 @at:10:00
- [ ] Send report to Alex @day:2026-11-30 @at:14:00-16:00
";

#[test]
fn today_is_split_into_blocks() {
    assert_eq!(
        today_at(DAY, "08:00"),
        vec![
            // Times only count on their own day.
            s("Earlier", &[("Left from Friday", "from Fri")]),
            // Blocks in time order; todos in a block in file order.
            s(
                "9:00–11:00",
                &[
                    ("Reply to Sam", ""),
                    ("Call the dentist", ""),
                    ("Insurance forms", "")
                ]
            ),
            s("11:00–12:00", &[("Gym", "")]),
            s(
                "14:00–16:00",
                &[("Write report", ""), ("Send report to Alex", "")]
            ),
            s("Anytime", &[("Clean the car", "")]),
            // A time on a todo that isn't for a day is kept but doesn't count.
            s("This week", &[("Clean the car again", "")]),
        ]
    );
}

#[test]
fn todos_left_in_a_finished_block_say_so() {
    let rows = today_at(DAY, "11:40");
    assert_eq!(
        rows[1],
        s(
            "9:00–11:00",
            &[
                ("Reply to Sam", "not done"),
                ("Call the dentist", ""),
                ("Insurance forms", "not done")
            ]
        )
    );
    // The block on now isn't over yet.
    assert_eq!(rows[2], s("11:00–12:00", &[("Gym", "")]));

    // A time with no end counts as an hour long.
    let text = "- [ ] Call @day:2026-11-30 @at:09:00\n";
    assert_eq!(today_at(text, "09:59"), vec![s("9:00", &[("Call", "")])]);
    assert_eq!(
        today_at(text, "10:00"),
        vec![s("9:00", &[("Call", "not done")])]
    );

    // The next day it's an ordinary todo left over, and the time no longer counts.
    let todos = Document::parse(text).todos();
    let tomorrow = screens(&todos, date(2026, 12, 1).and_time(t("08:00")));
    assert_eq!(tomorrow.today[0].title, "Earlier");
    assert_eq!(tomorrow.today[0].rows[0].label.as_deref(), Some("from Mon"));
}

#[test]
fn later_days_list_timed_todos_first() {
    let text = "\
- [ ] Untimed @day:2026-12-01
- [ ] Afternoon @day:2026-12-01 @at:14:00
- [ ] Morning @day:2026-12-01 @at:09:00-10:00
";
    let todos = Document::parse(text).todos();
    let screens = screens(&todos, today().and_time(t("08:00")));
    let titles: Vec<_> = screens.upcoming[0]
        .rows
        .iter()
        .map(|r| todos[r.todo].title.as_str())
        .collect();
    assert_eq!(titles, vec!["Morning", "Afternoon", "Untimed"]);
}

#[test]
fn setting_a_time_makes_it_a_todo_for_that_day() {
    let text = "\
- [ ] This week @week:2026-11-30
- [ ] Tomorrow @day:2026-12-01
- [ ] Last week @day:2026-11-20 @at:09:00
- [ ] Timed @day:2026-11-30 @at:09:00-11:00
    with a note
";
    let block = Some(slot("09:00", Some("11:00")));
    assert_eq!(
        apply_and_undo(text, &todo(text, "This week").set_time(block, today())),
        text.replace(
            "This week @week:2026-11-30",
            "This week @day:2026-11-30 @at:09:00-11:00"
        )
    );
    assert_eq!(
        apply_and_undo(text, &todo(text, "Tomorrow").set_time(block, today())),
        text.replace(
            "Tomorrow @day:2026-12-01",
            "Tomorrow @day:2026-12-01 @at:09:00-11:00"
        )
    );
    assert_eq!(
        apply_and_undo(text, &todo(text, "Last week").set_time(None, today())),
        text.replace(
            "Last week @day:2026-11-20 @at:09:00",
            "Last week @day:2026-11-30"
        )
    );
    // The note stays with it.
    assert_eq!(
        apply_and_undo(text, &todo(text, "Timed").set_time(None, today())),
        text.replace(
            "Timed @day:2026-11-30 @at:09:00-11:00",
            "Timed @day:2026-11-30"
        )
    );
    // Moving to another day keeps the time; moving to a week drops it.
    let timed = todo(text, "Timed");
    assert_eq!(
        apply_and_undo(text, &timed.move_to(Some(When::Day(date(2026, 12, 1))))),
        text.replace("@day:2026-11-30 @at", "@day:2026-12-01 @at")
    );
    assert_eq!(
        apply_and_undo(text, &timed.move_to(Some(When::Week(today())))),
        text.replace(
            "Timed @day:2026-11-30 @at:09:00-11:00",
            "Timed @week:2026-11-30"
        )
    );
}

const ORDER: &str = "\
# Monday

- [ ] A @day:2026-11-30
    note for A
- [ ] B @day:2026-11-30
Some text in between.
- [ ] C @day:2026-11-30
- [ ] D @day:2026-11-30
";

#[test]
fn moves_a_todo_with_its_note() {
    let a = todo(ORDER, "A");
    let c = todo(ORDER, "C");
    let d = todo(ORDER, "D");
    assert_eq!(
        apply_and_undo(ORDER, &a.place(Place::after(&c))),
        "\
# Monday

- [ ] B @day:2026-11-30
Some text in between.
- [ ] C @day:2026-11-30
- [ ] A @day:2026-11-30
    note for A
- [ ] D @day:2026-11-30
"
    );
    assert_eq!(
        apply_and_undo(ORDER, &d.place(Place::before(&a))),
        "\
# Monday

- [ ] D @day:2026-11-30
- [ ] A @day:2026-11-30
    note for A
- [ ] B @day:2026-11-30
Some text in between.
- [ ] C @day:2026-11-30
"
    );
    // After a todo means after its note too.
    assert_eq!(
        apply_and_undo(ORDER, &d.place(Place::after(&a))),
        "\
# Monday

- [ ] A @day:2026-11-30
    note for A
- [ ] D @day:2026-11-30
- [ ] B @day:2026-11-30
Some text in between.
- [ ] C @day:2026-11-30
"
    );
}

#[test]
fn dragging_into_another_block_changes_time_and_place() {
    let text = "\
- [ ] Reply to Sam @day:2026-11-30 @at:09:00-11:00
- [ ] Insurance forms @day:2026-11-30 @at:09:00-11:00
- [ ] Write report @day:2026-11-30 @at:14:00-16:00
";
    let forms = todo(text, "Insurance forms");
    let report = todo(text, "Write report");
    let change = forms.set_time_and_place(
        Some(slot("14:00", Some("16:00"))),
        today(),
        Place::after(&report),
    );
    assert_eq!(
        apply_and_undo(text, &change),
        "\
- [ ] Reply to Sam @day:2026-11-30 @at:09:00-11:00
- [ ] Write report @day:2026-11-30 @at:14:00-16:00
- [ ] Insurance forms @day:2026-11-30 @at:14:00-16:00
"
    );
}

#[test]
fn a_move_next_to_a_todo_that_has_gone_changes_nothing() {
    let a = todo(ORDER, "A");
    let gone = todo("- [ ] Gone\n", "Gone");
    let mut doc = Document::parse(ORDER);
    assert_eq!(doc.apply(&a.place(Place::before(&gone))), Err(NotFound));
    assert_eq!(doc.text(), ORDER);

    // Changing the time and then failing to move puts the time back too.
    let change = a.set_time_and_place(Some(slot("09:00", None)), today(), Place::after(&gone));
    assert_eq!(doc.apply(&change), Err(NotFound));
    assert_eq!(doc.text(), ORDER);
}

#[test]
fn adds_with_a_time() {
    let mut doc = Document::parse("");
    doc.apply(&Document::add(
        "Reply to Sam",
        Some(When::Day(today())),
        Some(slot("09:00", Some("11:00"))),
    ))
    .unwrap();
    assert_eq!(
        doc.text(),
        "- [ ] Reply to Sam @day:2026-11-30 @at:09:00-11:00\n"
    );
}
