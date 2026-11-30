//! Reading the file, and writing it back.

use todo_core::{Document, NaiveDate, When, todo_line};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

const SPEC_EXAMPLE: &str = "\
- [ ] Call the dentist @day:2026-12-01
- [ ] Reply to Sam @day:2026-11-27
- [ ] Clean the car @week:2026-11-30
- [ ] Sort out insurance @month:2026-12
- [ ] Submit visa form @by:2026-12-05
    Needs the passport photo first
- [ ] Learn Rust
- [x] Buy milk @day:2026-11-30 done:2026-11-30
";

#[test]
fn untouched_file_saves_byte_for_byte() {
    let files = [
        "",
        "\n",
        "\n\n\n",
        "- [ ] No newline at the end",
        SPEC_EXAMPLE,
        "# My list\n\nSome notes to self.\n\n- [ ] A todo @day:2026-12-01\n    with a note\n\tand a tab note\n\n## Later\n- [ ] Another\n",
        "- [ ] Windows line endings @day:2026-12-01\r\n- [x] Done done:2026-11-30\r\n",
        "- [ ]   extra   spaces   @day:2026-12-01   \n",
        "Unicode ✓ café 日本語 🎉\n- [ ] Ünïcödé todo\n",
        "- [ ] Broken @day:2026-13-40\n- [ ] Two whens @day:2026-12-01 @week:2026-11-30\n",
        "-[ ] not a todo\n- [] not a todo\n  - [ ] indented, not a todo\n",
    ];
    for text in files {
        assert_eq!(Document::parse(text).text(), text, "round trip of {text:?}");
    }
}

#[test]
fn reads_the_spec_example() {
    let todos = Document::parse(SPEC_EXAMPLE).todos();
    let summary: Vec<_> = todos
        .iter()
        .map(|t| (t.done, t.title.as_str(), t.when, t.done_on))
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                false,
                "Call the dentist",
                Some(When::Day(date(2026, 12, 1))),
                None
            ),
            (
                false,
                "Reply to Sam",
                Some(When::Day(date(2026, 11, 27))),
                None
            ),
            (
                false,
                "Clean the car",
                Some(When::Week(date(2026, 11, 30))),
                None
            ),
            (
                false,
                "Sort out insurance",
                Some(When::Month(date(2026, 12, 1))),
                None
            ),
            (
                false,
                "Submit visa form",
                Some(When::By(date(2026, 12, 5))),
                None
            ),
            (false, "Learn Rust", None, None),
            (
                true,
                "Buy milk",
                Some(When::Day(date(2026, 11, 30))),
                Some(date(2026, 11, 30))
            ),
        ]
    );
    assert_eq!(todos[4].note, vec!["Needs the passport photo first"]);
    assert_eq!(
        todos[4].raw_note,
        vec!["    Needs the passport photo first"]
    );
    assert!(todos.iter().all(|t| !t.has_problem()));
    // Indexes point at each todo's line in the file.
    assert_eq!(
        todos.iter().map(|t| t.index).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4, 6, 7]
    );
}

#[test]
fn other_lines_are_ignored() {
    let text = "# Heading\n\nJust some text\n- [ ] Real todo\n\n    indented after a blank line\n";
    let todos = Document::parse(text).todos();
    assert_eq!(todos.len(), 1);
    assert_eq!(todos[0].title, "Real todo");
    assert!(todos[0].note.is_empty(), "a blank line ends the note");
}

#[test]
fn notes_can_use_tabs_or_spaces() {
    let todos = Document::parse("- [ ] A\n\tfirst\n    second\n  third\n- [ ] B\n").todos();
    assert_eq!(todos[0].note, vec!["first", "second", "third"]);
    assert_eq!(todos[1].title, "B");
}

#[test]
fn broken_tags_are_kept_and_flagged() {
    let todos = Document::parse(
        "- [ ] Bad date @day:2026-13-40\n- [ ] Two whens @day:2026-12-01 @week:2026-11-30\n- [ ] Bad month @month:2026-13\n",
    )
    .todos();

    assert_eq!(todos[0].title, "Bad date");
    assert_eq!(todos[0].bad_tags, vec!["@day:2026-13-40"]);
    assert_eq!(todos[0].when, None);
    assert_eq!(todos[0].full_title(), "Bad date @day:2026-13-40");

    // The last "when" tag counts; the extra one is flagged.
    assert_eq!(todos[1].when, Some(When::Week(date(2026, 11, 30))));
    assert_eq!(todos[1].bad_tags, vec!["@day:2026-12-01"]);

    assert!(todos[2].has_problem());
}

#[test]
fn tags_only_count_at_the_end() {
    let todos = Document::parse(
        "- [ ] Ask about @day:2026-12-01 at work\n- [ ] Email @sam @day:2026-12-01\n",
    )
    .todos();
    assert_eq!(todos[0].title, "Ask about @day:2026-12-01 at work");
    assert_eq!(todos[0].when, None);
    assert!(!todos[0].has_problem());
    assert_eq!(todos[1].title, "Email @sam");
    assert_eq!(todos[1].when, Some(When::Day(date(2026, 12, 1))));
}

#[test]
fn reads_capital_x_and_windows_line_endings() {
    let todos = Document::parse("- [X] Shouted done:2026-11-30\r\n").todos();
    assert!(todos[0].done);
    assert_eq!(todos[0].title, "Shouted");
    assert_eq!(todos[0].done_on, Some(date(2026, 11, 30)));
}

#[test]
fn builds_lines() {
    assert_eq!(
        todo_line(
            false,
            "Call the dentist",
            Some(When::Day(date(2026, 12, 1))),
            None,
            None
        ),
        "- [ ] Call the dentist @day:2026-12-01"
    );
    assert_eq!(
        todo_line(
            false,
            "Sort out insurance",
            Some(When::Month(date(2026, 12, 1))),
            None,
            None
        ),
        "- [ ] Sort out insurance @month:2026-12"
    );
    assert_eq!(
        todo_line(
            true,
            "Buy milk",
            Some(When::Day(date(2026, 11, 30))),
            None,
            Some(date(2026, 11, 30))
        ),
        "- [x] Buy milk @day:2026-11-30 done:2026-11-30"
    );
    assert_eq!(
        todo_line(false, "  Learn\nRust  ", None, None, None),
        "- [ ] Learn Rust"
    );
    // An open todo never carries a done date.
    assert_eq!(
        todo_line(false, "Undo me", None, None, Some(date(2026, 11, 30))),
        "- [ ] Undo me"
    );
}
