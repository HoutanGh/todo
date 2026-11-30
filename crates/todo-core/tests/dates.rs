//! The date rules: where each todo shows, and its label.

use todo_core::{Choice, Document, NaiveDate, NaiveTime, Screen, When, screens, week_start};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// Each section of a screen as (title, [(todo title, label)]).
fn show(text: &str, today: NaiveDate, screen: Screen) -> Vec<(String, Vec<(String, String)>)> {
    show_at(text, today, "00:00", screen)
}

/// The same, at a time of day like "11:40".
fn show_at(
    text: &str,
    today: NaiveDate,
    time: &str,
    screen: Screen,
) -> Vec<(String, Vec<(String, String)>)> {
    let todos = Document::parse(text).todos();
    let time = NaiveTime::parse_from_str(time, "%H:%M").unwrap();
    let screens = screens(&todos, today.and_time(time));
    screens
        .get(screen)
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
fn spec_example_today_screen() {
    // Tue 1 Dec 2026, as in the spec's picture.
    assert_eq!(
        show(SPEC_EXAMPLE, date(2026, 12, 1), Screen::Today),
        vec![
            s("Earlier", &[("Reply to Sam", "from Fri")]),
            s("Anytime", &[("Call the dentist", "")]),
            s("Due", &[("Submit visa form", "4 days left")]),
            s("This week", &[("Clean the car", "")]),
            s("This month", &[("Sort out insurance", "")]),
        ]
    );
    assert_eq!(
        show(SPEC_EXAMPLE, date(2026, 12, 1), Screen::Someday),
        vec![s("Someday", &[("Learn Rust", "")])]
    );
    assert_eq!(
        show(SPEC_EXAMPLE, date(2026, 12, 1), Screen::Done),
        vec![s("Yesterday", &[("Buy milk", "")])]
    );
    assert_eq!(
        show(SPEC_EXAMPLE, date(2026, 12, 1), Screen::Upcoming),
        vec![]
    );
}

#[test]
fn days_roll_over_with_labels() {
    let text = "\
- [ ] Six days ago @day:2026-11-25
- [ ] A week ago @day:2026-11-24
- [ ] Yesterday @day:2026-11-30
- [ ] Today @day:2026-12-01
- [ ] Tomorrow @day:2026-12-02
- [ ] Next Friday @day:2026-12-11
- [ ] Last year @day:2025-12-24
";
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Today),
        vec![
            s(
                "Earlier",
                &[
                    ("Six days ago", "from Wed"),
                    ("A week ago", "from 24 Nov"),
                    ("Yesterday", "from Mon"),
                    ("Last year", "from 24 Dec 2025"),
                ]
            ),
            s("Anytime", &[("Today", "")]),
        ]
    );
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Upcoming),
        vec![
            s("Tomorrow · Wed 2 Dec", &[("Tomorrow", "")]),
            s("Fri 11 Dec", &[("Next Friday", "")]),
        ]
    );
}

#[test]
fn weeks_roll_over_with_labels() {
    let text = "\
- [ ] Last week @week:2026-11-23
- [ ] Three weeks ago @week:2026-11-09
- [ ] This week, tagged on a Thursday @week:2026-12-03
- [ ] Next week @week:2026-12-07
- [ ] In two weeks @week:2026-12-14
";
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Today),
        vec![s(
            "This week",
            &[
                ("Last week", "from last week"),
                ("Three weeks ago", "from 3 weeks ago"),
                ("This week, tagged on a Thursday", ""),
            ]
        )]
    );
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Upcoming),
        vec![
            s("Next week", &[("Next week", "")]),
            s("Week of 14 Dec", &[("In two weeks", "")])
        ]
    );
}

#[test]
fn week_across_the_new_year() {
    // Mon 28 Dec 2026 to Sun 3 Jan 2027 is one week.
    let text = "- [ ] Monday tag @week:2026-12-28\n- [ ] Thursday tag @week:2026-12-31\n";
    assert_eq!(week_start(date(2027, 1, 3)), date(2026, 12, 28));
    for today in [date(2026, 12, 28), date(2027, 1, 1), date(2027, 1, 3)] {
        assert_eq!(
            show(text, today, Screen::Today),
            vec![s("This week", &[("Monday tag", ""), ("Thursday tag", "")])],
            "on {today}"
        );
    }
    assert_eq!(
        show(text, date(2027, 1, 4), Screen::Today),
        vec![s(
            "This week",
            &[
                ("Monday tag", "from last week"),
                ("Thursday tag", "from last week")
            ]
        )]
    );
    // From the week before, it's next week.
    assert_eq!(
        show(text, date(2026, 12, 24), Screen::Upcoming),
        vec![s("Next week", &[("Monday tag", ""), ("Thursday tag", "")])]
    );
}

#[test]
fn months_roll_over_with_labels() {
    let text = "\
- [ ] Last month @month:2026-11
- [ ] This month @month:2026-12
- [ ] Next month @month:2027-01
- [ ] Later @month:2027-03
";
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Today),
        vec![s(
            "This month",
            &[("Last month", "from November"), ("This month", "")]
        )]
    );
    assert_eq!(
        show(text, date(2026, 12, 31), Screen::Upcoming),
        vec![
            s("January 2027", &[("Next month", "")]),
            s("March 2027", &[("Later", "")])
        ]
    );
    assert_eq!(
        show(text, date(2027, 1, 15), Screen::Today),
        vec![s(
            "This month",
            &[
                ("Last month", "from November 2026"),
                ("This month", "from December 2026"),
                ("Next month", "")
            ]
        )]
    );
}

#[test]
fn deadlines_count_down() {
    let text = "\
- [ ] Four left @by:2026-12-05
- [ ] Tomorrow @by:2026-12-02
- [ ] Today @by:2026-12-01
- [ ] Yesterday @by:2026-11-30
- [ ] Late @by:2026-11-29
";
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Today),
        vec![s(
            "Due",
            &[
                ("Four left", "4 days left"),
                ("Tomorrow", "due tomorrow"),
                ("Today", "due today"),
                ("Yesterday", "1 day late"),
                ("Late", "2 days late"),
            ]
        )]
    );
    // Deadlines never show in Upcoming.
    assert_eq!(show(text, date(2026, 12, 1), Screen::Upcoming), vec![]);
}

#[test]
fn month_lengths_and_leap_years() {
    // 2028 is a leap year: 27 Feb to 1 Mar is 3 days; in 2027 it's 2.
    assert_eq!(
        show(
            "- [ ] Form @by:2028-03-01\n",
            date(2028, 2, 27),
            Screen::Today
        ),
        vec![s("Due", &[("Form", "3 days left")])]
    );
    assert_eq!(
        show(
            "- [ ] Form @by:2027-03-01\n",
            date(2027, 2, 27),
            Screen::Today
        ),
        vec![s("Due", &[("Form", "2 days left")])]
    );
    assert_eq!(
        show(
            "- [ ] Slid @day:2028-02-28\n",
            date(2028, 3, 1),
            Screen::Today
        ),
        vec![s("Earlier", &[("Slid", "from Mon")])]
    );
    // Menu choices turn into real dates.
    assert_eq!(
        Choice::Tomorrow.when(date(2028, 2, 28)),
        Some(When::Day(date(2028, 2, 29)))
    );
    assert_eq!(
        Choice::Tomorrow.when(date(2027, 2, 28)),
        Some(When::Day(date(2027, 3, 1)))
    );
    assert_eq!(
        Choice::Tomorrow.when(date(2026, 12, 31)),
        Some(When::Day(date(2027, 1, 1)))
    );
    assert_eq!(
        Choice::NextMonth.when(date(2026, 1, 31)),
        Some(When::Month(date(2026, 2, 1)))
    );
    assert_eq!(
        Choice::NextMonth.when(date(2026, 12, 15)),
        Some(When::Month(date(2027, 1, 1)))
    );
    assert_eq!(
        Choice::ThisWeek.when(date(2027, 1, 1)),
        Some(When::Week(date(2026, 12, 28)))
    );
    assert_eq!(
        Choice::NextWeek.when(date(2026, 12, 31)),
        Some(When::Week(date(2027, 1, 4)))
    );
    assert_eq!(
        Choice::ThisMonth.when(date(2026, 12, 31)),
        Some(When::Month(date(2026, 12, 1)))
    );
    assert_eq!(Choice::Someday.when(date(2026, 12, 31)), None);
}

#[test]
fn done_today_stays_until_tomorrow() {
    let text = "\
- [x] Done today @day:2026-11-30 done:2026-12-01
- [x] Done today, someday one done:2026-12-01
- [x] Done today, due one @by:2026-12-20 done:2026-12-01
- [x] Done yesterday @day:2026-11-30 done:2026-11-30
- [ ] Still open @day:2026-12-01
";
    let today = date(2026, 12, 1);
    assert_eq!(
        show(text, today, Screen::Today),
        vec![
            s("Earlier", &[("Done today", "from Mon")]),
            s("Anytime", &[("Still open", "")]),
            s("Due", &[("Done today, due one", "19 days left")]),
        ]
    );
    assert_eq!(
        show(text, today, Screen::Someday),
        vec![s("Someday", &[("Done today, someday one", "")])]
    );

    // The next day, they've gone from Today but are still in Done.
    let tomorrow = date(2026, 12, 2);
    assert_eq!(
        show(text, tomorrow, Screen::Today),
        vec![s("Earlier", &[("Still open", "from Tue")])]
    );
    assert_eq!(show(text, tomorrow, Screen::Someday), vec![]);
}

#[test]
fn done_screen_is_newest_first() {
    let text = "\
- [x] Old done:2026-11-20
- [x] No date
- [x] Yesterday A done:2026-11-30
- [ ] Open
- [x] Today done:2026-12-01
- [x] Yesterday B done:2026-11-30
";
    assert_eq!(
        show(text, date(2026, 12, 1), Screen::Done),
        vec![
            s("Today", &[("Today", "")]),
            s("Yesterday", &[("Yesterday B", ""), ("Yesterday A", "")]),
            s("Fri 20 Nov", &[("Old", "")]),
            s("Earlier", &[("No date", "")]),
        ]
    );
}

#[test]
fn broken_todos_show_in_someday() {
    let text = "- [ ] Bad date @day:2026-13-40\n- [ ] Two whens @day:2026-12-01 @week:2026-11-30\n";
    let today = date(2026, 12, 1);
    assert_eq!(show(text, today, Screen::Today), vec![]);
    assert_eq!(
        show(text, today, Screen::Someday),
        vec![s("Someday", &[("Bad date", ""), ("Two whens", "")])]
    );
}

#[test]
fn open_counts() {
    let todos = Document::parse(SPEC_EXAMPLE).todos();
    let screens = screens(&todos, date(2026, 12, 1).and_time(NaiveTime::MIN));
    assert_eq!(screens.open_count(Screen::Today, &todos), 5);
    assert_eq!(screens.open_count(Screen::Someday, &todos), 1);
    assert_eq!(screens.open_count(Screen::Done, &todos), 0);
}
