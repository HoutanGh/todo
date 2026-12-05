//! `#tags` in a todo's text, and showing only one tag's todos.

use todo_core::{Document, NaiveDate, Screen, When, all_tags, screens, tag_name};

fn now() -> todo_core::NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 5)
        .unwrap()
        .and_hms_opt(10, 0, 0)
        .unwrap()
}

const LIST: &str = "\
- [ ] Release the app #Kanhwa
- [ ] Call the dentist @day:2026-12-05
- [ ] Fix the review issue #kanhwa #work @day:2026-12-05
- [ ] Issue #3 is a number, not a tag
- [x] Old thing #kanhwa done:2026-12-01
";

#[test]
fn reads_tags_from_the_text() {
    let todos = Document::parse(LIST).todos();
    assert_eq!(todos[0].tags(), ["kanhwa"]);
    assert_eq!(todos[0].plain_title(), "Release the app");
    assert_eq!(todos[2].tags(), ["kanhwa", "work"]);
    assert_eq!(todos[2].plain_title(), "Fix the review issue");
    assert_eq!(todos[2].when, Some(When::Day(NaiveDate::from_ymd_opt(2026, 12, 5).unwrap())));
    assert!(todos[3].tags().is_empty());
    assert_eq!(todos[3].plain_title(), "Issue #3 is a number, not a tag");
    assert_eq!(all_tags(&todos), ["kanhwa", "work"]);
}

#[test]
fn what_counts_as_a_tag() {
    assert_eq!(tag_name("#side-project").as_deref(), Some("side-project"));
    assert_eq!(tag_name("#a_b2").as_deref(), Some("a_b2"));
    assert_eq!(tag_name("#"), None);
    assert_eq!(tag_name("#3"), None);
    assert_eq!(tag_name("#kanhwa,"), None);
    assert_eq!(tag_name("kanhwa"), None);
}

#[test]
fn a_tag_keeps_its_place_when_the_line_is_rewritten() {
    let doc = Document::parse(LIST);
    let todo = &doc.todos()[0];
    let mut doc = doc.clone();
    doc.apply(&todo.toggle_done(NaiveDate::from_ymd_opt(2026, 12, 5).unwrap()))
        .unwrap();
    assert_eq!(doc.lines()[0], "- [x] Release the app #Kanhwa done:2026-12-05");
}

#[test]
fn only_tag_keeps_that_tags_rows() {
    let todos = Document::parse(LIST).todos();
    let all = screens(&todos, now());
    let only = all.clone().only_tag(&todos, "kanhwa");
    let titles = |screen: Screen| -> Vec<String> {
        only.get(screen)
            .iter()
            .flat_map(|s| &s.rows)
            .map(|r| todos[r.todo].plain_title())
            .collect()
    };
    assert_eq!(titles(Screen::Today), ["Fix the review issue"]);
    assert_eq!(titles(Screen::Someday), ["Release the app"]);
    assert_eq!(titles(Screen::Done), ["Old thing"]);
    assert_eq!(all.open_count(Screen::Today, &todos), 2);
    assert_eq!(only.open_count(Screen::Today, &todos), 1);
}

#[test]
fn a_tag_page_shows_all_its_todos() {
    let todos = Document::parse(LIST).todos();
    let page = screens(&todos, now()).tag_page(&todos, "kanhwa");
    let summary: Vec<(String, Vec<String>)> = page
        .iter()
        .map(|s| {
            (
                s.title.clone(),
                s.rows.iter().map(|r| todos[r.todo].plain_title()).collect(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("Today".to_owned(), vec!["Fix the review issue".to_owned()]),
            ("Someday".to_owned(), vec!["Release the app".to_owned()]),
            ("Done".to_owned(), vec!["Old thing".to_owned()]),
        ]
    );
}
