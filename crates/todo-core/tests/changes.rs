//! Changing the file: every change finds its todo by text, touches only its own
//! lines, and can be undone.

use todo_core::{Change, Choice, Document, NaiveDate, NotFound, When};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn today() -> NaiveDate {
    date(2026, 12, 1)
}

const FILE: &str = "\
# My list

- [ ] Call the dentist @day:2026-12-01
- [ ]   Odd   spacing   kept @day:2026-11-27
- [ ] Submit visa form @by:2026-12-05
    Needs the passport photo first
Some text an agent left.
- [ ] Learn Rust
";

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

fn todo(text: &str, title: &str) -> todo_core::Todo {
    Document::parse(text)
        .todos()
        .into_iter()
        .find(|t| t.title == title)
        .unwrap()
}

#[test]
fn tick_off_changes_one_line() {
    let changed = apply_and_undo(FILE, &todo(FILE, "Call the dentist").toggle_done(today()));
    assert_eq!(
        changed,
        FILE.replace(
            "- [ ] Call the dentist @day:2026-12-01",
            "- [x] Call the dentist @day:2026-12-01 done:2026-12-01"
        )
    );

    // And back again.
    let back = apply_and_undo(
        &changed,
        &todo(&changed, "Call the dentist").toggle_done(today()),
    );
    assert_eq!(back, FILE);
}

#[test]
fn tick_off_keeps_the_note() {
    let changed = apply_and_undo(FILE, &todo(FILE, "Submit visa form").toggle_done(today()));
    assert!(changed.contains(
        "- [x] Submit visa form @by:2026-12-05 done:2026-12-01\n    Needs the passport photo first\n"
    ));
}

#[test]
fn add_goes_at_the_end() {
    let add = Document::add("Clean the car", Choice::ThisWeek.when(today()), None);
    assert_eq!(
        apply_and_undo(FILE, &add),
        format!("{FILE}- [ ] Clean the car @week:2026-11-30\n")
    );

    // Before trailing blank lines, and into an empty file.
    assert_eq!(
        apply_and_undo("- [ ] A\n\n\n", &Document::add("B", None, None)),
        "- [ ] A\n- [ ] B\n\n\n"
    );
    let mut empty = Document::parse("");
    empty.apply(&Document::add("First", None, None)).unwrap();
    assert_eq!(empty.text(), "- [ ] First\n");

    // A file without a final newline gets one.
    let mut no_newline = Document::parse("- [ ] A");
    no_newline.apply(&Document::add("B", None, None)).unwrap();
    assert_eq!(no_newline.text(), "- [ ] A\n- [ ] B\n");
}

#[test]
fn move_changes_the_when() {
    let changed = apply_and_undo(
        FILE,
        &todo(FILE, "Learn Rust").move_to(Choice::NextMonth.when(today())),
    );
    assert!(changed.ends_with("- [ ] Learn Rust @month:2027-01\n"));

    let changed = apply_and_undo(FILE, &todo(FILE, "Call the dentist").move_to(None));
    assert!(changed.contains("\n- [ ] Call the dentist\n"));
}

#[test]
fn move_fixes_a_broken_tag() {
    let text = "- [ ] Bad @day:2026-13-40\n";
    let bad = todo(text, "Bad");
    // Ticking off keeps the unreadable tag...
    assert_eq!(
        apply_and_undo(text, &bad.toggle_done(today())),
        "- [x] Bad @day:2026-13-40 done:2026-12-01\n"
    );
    // ...moving replaces it.
    assert_eq!(
        apply_and_undo(text, &bad.move_to(Some(When::Day(today())))),
        "- [ ] Bad @day:2026-12-01\n"
    );
}

#[test]
fn edit_changes_text_and_note() {
    let changed = apply_and_undo(
        FILE,
        &todo(FILE, "Submit visa form").edit("Submit the visa form", "Photo first\n\nThen the fee"),
    );
    assert!(changed.contains(
        "- [ ] Submit the visa form @by:2026-12-05\n    Photo first\n    Then the fee\nSome text"
    ));

    let changed = apply_and_undo(
        FILE,
        &todo(FILE, "Learn Rust").edit("Learn Rust", "Start with the book"),
    );
    assert!(changed.ends_with("- [ ] Learn Rust\n    Start with the book\n"));
}

#[test]
fn delete_takes_the_note_with_it() {
    let changed = apply_and_undo(FILE, &todo(FILE, "Submit visa form").delete());
    assert!(!changed.contains("visa"));
    assert!(!changed.contains("passport"));
    assert!(changed.contains("kept @day:2026-11-27\nSome text an agent left.\n"));
}

#[test]
fn change_survives_an_agent_edit_elsewhere() {
    // The app read the file, then an agent added a line at the top and one at the end.
    let tick = todo(FILE, "Learn Rust").toggle_done(today());
    let agent_version =
        format!("- [ ] Added by an agent @day:2026-12-02\n{FILE}- [ ] Another one\n");
    let mut doc = Document::parse(&agent_version);
    doc.apply(&tick).unwrap();
    assert_eq!(
        doc.text(),
        agent_version.replace("- [ ] Learn Rust\n", "- [x] Learn Rust done:2026-12-01\n")
    );
}

#[test]
fn change_fails_if_the_agent_changed_that_todo() {
    let tick = todo(FILE, "Learn Rust").toggle_done(today());
    let agent_version = FILE.replace("- [ ] Learn Rust", "- [ ] Learn Rust @month:2027-01");
    let mut doc = Document::parse(&agent_version);
    assert_eq!(doc.apply(&tick), Err(NotFound));
    assert_eq!(doc.text(), agent_version, "nothing changed");
}

#[test]
fn identical_lines_use_the_nearest() {
    let text = "- [ ] Water plants\n- [ ] Other\n- [ ] Water plants\n";
    let second = &Document::parse(text).todos()[2];
    assert_eq!(second.index, 2);
    assert_eq!(
        apply_and_undo(text, &second.toggle_done(today())),
        "- [ ] Water plants\n- [ ] Other\n- [x] Water plants done:2026-12-01\n"
    );
}

#[test]
fn undo_of_delete_goes_back_in_place_even_after_other_changes() {
    let mut doc = Document::parse(FILE);
    let undo_delete = doc.apply(&todo(FILE, "Call the dentist").delete()).unwrap();
    // An agent adds a todo at the end in the meantime.
    let mut doc = Document::parse(&format!("{}- [ ] New\n", doc.text()));
    doc.apply(&undo_delete).unwrap();
    assert_eq!(doc.text(), format!("{FILE}- [ ] New\n"));
}

#[test]
fn other_lines_stay_byte_for_byte() {
    let text =
        "Intro  with  spaces \n\n- [ ] Target\n\t- weird tab line\r\n- [X] Shout done:2026-11-30\n";
    let changed = apply_and_undo(text, &todo(text, "Target").toggle_done(today()));
    assert_eq!(
        changed,
        text.replace("- [ ] Target", "- [x] Target done:2026-12-01")
    );
}
