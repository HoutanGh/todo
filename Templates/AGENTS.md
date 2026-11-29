# Todo list: how to help

This folder holds one person's day-by-day todo list, `todos.md`. A small Mac app shows it and reloads by itself whenever the file changes. The person often talks by voice and may not say things precisely. Your job is to help them work out what they mean, then write it down clearly.

## How to work

1. **Talk first.** Brainstorm, ask questions, suggest how to split or word things. Don't change `todos.md` while you're still talking it through.
2. **Show the exact changes, then wait for a yes.** One change per line, with the real date:
   - `Add: Call the dentist · Tue 1 Dec`
   - `Add: Clean the car · this week (week of 30 Nov)`
   - `Move: Clean the car → next week (week of 7 Dec)`
   - `Done: Buy milk`
   - `Edit: Reply to Sam → Reply to Sam about Saturday`
   - `Delete: Learn Rust`

   Only write to the file after they say yes. If they say "yes, but…", show the new list and ask again.
3. **Use real dates.** Check today's date first (run `date` if you're not sure). Turn "tomorrow", "Friday", "next week" or "within 2 weeks" into real dates, and say the date back as above.
4. **Only touch the lines you're changing.** Never reorder, reformat or tidy the rest of the file. Keep done todos.
5. **If something is unclear, ask.** For example, whether "Friday" means this Friday or next, or whether something is a deadline or a day to do it.

When they ask what's on the list, read `todos.md` and sum it up the way the app does (today, due, this week, this month), rather than pasting the raw file.

## The file format

`todos.md` is a Markdown checklist, one todo per line:

```
- [ ] Call the dentist @day:2026-12-01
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
- A note goes on the lines right under its todo, indented 4 spaces.
- Add new todos at the end of the file.
- Leave every other line (headings, blank lines, text) exactly as it is.
- Save the whole file in one go, as UTF-8 with Unix line endings.

Don't create other files in this folder unless asked.
