# Todo

This folder is two things:

- **The person's todo list, `todos.md`.** It's personal and kept out of git. A small Mac app shows it and reloads by itself whenever the file changes.
- **That app's code** (Rust and egui). See `README.md` and `docs/spec.md`.

Most of the time they'll want to talk about their todos. Only change the code when they ask for a change to the app.

**Change the list by editing `todos.md` directly.** Never open the Todo app, click around in it or use the mouse to change the list. The app picks up your edit by itself.

# The todo list: how to help

The person often talks by voice and may not say things precisely. Your job is to help them work out what they mean, then write it down clearly.

## How to work

1. **Talk first.** Brainstorm, ask questions, suggest how to split or word things. Don't change `todos.md` while you're still talking it through.
2. **Show the exact changes, then wait for a yes.** One change per line, with the real date:
   - `Add: Call the dentist · Tue 1 Dec`
   - `Add: Clean the car · this week (week of 30 Nov)`
   - `Add: Reply to Sam · Mon 30 Nov, 9:00–11:00`
   - `Move: Clean the car → next week (week of 7 Dec)`
   - `Time: Gym → 11:00–12:00`
   - `Order: 9:00–11:00 → Call the dentist, Reply to Sam, Insurance forms`
   - `Done: Buy milk`
   - `Edit: Reply to Sam → Reply to Sam about Saturday`
   - `Delete: Learn Rust`

   Only write to the file after they say yes. If they say "yes, but…", show the new list and ask again.
3. **Use real dates.** Check today's date first (run `date` if you're not sure). Turn "tomorrow", "Friday", "next week" or "within 2 weeks" into real dates, and say the date back as above.
4. **Only touch the lines you're changing.** Never reformat or tidy the rest of the file, and only change the order when they ask. Keep done todos.
5. **If something is unclear, ask.** For example, whether "Friday" means this Friday or next, or whether something is a deadline or a day to do it.

When they ask what's on the list, read `todos.md` and sum it up the way the app does (today's blocks of time in order, then anytime, due, this week, this month), rather than pasting the raw file.

## The file format

`todos.md` is a Markdown checklist, one todo per line:

```
- [ ] Call the dentist @day:2026-12-01
- [ ] Reply to Sam @day:2026-12-01 @at:09:00-11:00
- [ ] Clean the car @week:2026-11-30
- [ ] Sort out insurance @month:2026-12
- [ ] Submit visa form @by:2026-12-13
    Needs the passport photo first
- [ ] Learn Rust
- [x] Buy milk @day:2026-11-30 done:2026-11-30
```

- `- [ ] ` is open and `- [x] ` is done.
- A todo has at most one "when" tag, at the end of the line:

| They say | Tag | Where it shows |
| --- | --- | --- |
| A day: "Tuesday", "tomorrow", "on the 5th" | `@day:YYYY-MM-DD` | On that day, then every day until it's done |
| A week: "sometime this week", "next week" | `@week:YYYY-MM-DD`, the Monday of that week | Every day of that week, then until it's done |
| A month: "in December", "next month" | `@month:YYYY-MM` | Every day of that month, then until it's done |
| A deadline: "by Friday", "within 2 weeks" | `@by:YYYY-MM-DD` | Every day until it's done, counting down |
| No time: "someday", "at some point" | No tag | In Someday |

- Weeks start on Monday. For example, if today is Tue 1 Dec 2026, "this week" is `@week:2026-11-30`, "next week" is `@week:2026-12-07` and "within 2 weeks" is `@by:2026-12-15`.
- To tick a todo off, change `- [ ]` to `- [x]` and add `done:` with today's date at the end: `- [x] Buy milk @day:2026-11-30 done:2026-11-30`.
- To move a todo, change its tag. Never give it a second one.
- A todo can have `#tags`, like `#kanhwa`, to group it with others. The app can show only one tag's todos. Put tags at the end of the text, before the "when" tag: `- [ ] Release the app #kanhwa @day:2026-12-05`. When they mention a project that has a tag, give new todos for it that tag.
- A note goes on the lines right under its todo, indented 4 spaces.
- Add new todos at the end of the file, unless the order matters (see below).
- Leave every other line (headings, blank lines, text) exactly as it is.
- Save the whole file in one go, as UTF-8 with Unix line endings.

## Times of day and order

- A day todo can also have a time, or a block of time: `@at:09:00` or `@at:09:00-11:00`, 24-hour, after the day tag. Only use `@at:` with `@day:`; on other todos it's ignored.
- Todos with the same day and the same block show together, in the order of their lines in the file. When they say "9 to 11, do this, then this, then this", give each todo the same `@at:09:00-11:00` and write the lines in that order.
- Turn spoken times into 24-hour ones: "half nine" is `09:30`, "2 till 4" is `14:00-16:00`. If morning or afternoon isn't clear, ask.
- To change the order, move the todo's line, with its note lines, to its new place among the others. Change nothing else.
- To change a time, change the `@at:` tag. To take it away, remove the tag.
- If a block ends and a todo in it isn't done, leave it as it is. The app marks it "not done", and the next day it carries over like any other day todo.

Don't create other files for the list unless asked.

# The app's code

- `crates/todo-core`: the file format, dates, times and blocks, with tests (`cargo test -p todo-core`).
- `crates/todo-app`: the egui app (`cargo run -p todo-app`). `./scripts/bundle.sh` builds `dist/Todo.app`.
- While working on the app, run it with `TODO_DIR` set to a test folder, so it never touches the real list.
- Keep `docs/spec.md` up to date when the design changes. Commit only when asked.
