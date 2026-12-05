# Todo — spec

Last updated 30 Nov 2026. "Todo" is a working name; rename any time.

A small Mac app for a day-by-day todo list. You can type into it like any app, or open a Claude or Codex session in the list's folder, talk it through, brainstorm, and have the agent add or change things. The app is complete on its own; the agent is an optional second way in, for when typing it out clearly is hard.

## How it works

### Every todo has one "when"

| When | Example | Where it shows | In the file |
| --- | --- | --- | --- |
| A day | "call the dentist Tuesday" | Today, on that day | `@day:2026-12-01` |
| A week | "clean the car sometime this week" | This week, every day of that week | `@week:2026-11-30` (the Monday) |
| A month | "sort out insurance in December" | This month, every day of that month | `@month:2026-12` |
| A deadline | "submit the form within 2 weeks" | Due, every day until it's done | `@by:2026-12-13` |
| None | "learn Rust someday" | Someday, never in Today | no tag |

Relative phrases like "tomorrow" or "within 2 weeks" are turned into real dates when the todo is added, by the agent or by the app's "when" menu. The file only ever holds real dates.

### Times of day and order

A day todo can also have a time, or a block of time: "9 to 11, reply to Sam, then call the dentist, then do the insurance forms". In the file that's `@at:09:00-11:00` on each of those todos, and the order of their lines is the order to do them.

- On Today, todos with the same block show together, blocks in time order. A block with no end time counts as an hour long.
- The order within a block, or any section, is the order of the lines in the file. Dragging a todo, or ⌥⌘↑ and ⌥⌘↓, moves its line.
- A time only counts on the day it's for. Giving a todo a time makes it a todo for today, unless it's already for today or a later day.
- When a block ends with todos in it not done, they stay in it, labelled "not done", so you can see what slipped and drag it into a later block. The next day they carry over like any day todo, and the old time no longer counts. The app never changes the file by itself.

### Rolling over

Nothing undone disappears. It stays in view until you tick it off or move it.

- A day todo whose day has passed shows at the top of Today, under Earlier, labelled with its original day: "from Fri", or "from 3 Nov" once it's more than 6 days old.
- A week todo carries into This week: "from last week", "from 2 weeks ago".
- A month todo carries into This month: "from November".
- A deadline stays in Due: "4 days left", "due tomorrow", "due today", "1 day late", "2 days late".

This is worked out when the list is shown. The file keeps the original date, so you can see how long something has slid. Moving a todo changes its date.

A new day starts at midnight, local time. Weeks start on Monday.

### Screens

A sidebar with Today, Upcoming, Someday and Done, then Tags, and Settings at the bottom. The button beside the window buttons, or ⌃⌘S, hides and shows it.

```
Today                        +  New todo         Today ⌄
Tuesday 1 December
     Earlier   ○ Reply to Sam                  from Fri
        9:00 │ ○ Write the plan
             │ ○ Call the dentist
       11:00 │
 11:40 ●──────────────────────────────────────────────
       14:00 │ ○ Write report
       16:00 │
     Anytime   ○ Clean the car
         Due   ○ Submit visa form              4 days left
   This week   ○ Clean the car
  This month   ○ Sort out insurance
```

- **Today:** a time column on the left says when for each section: Earlier (day todos left over from earlier days), today's blocks of time, Anytime (today's todos with no time), then Due, This week and This month. Each block shows its start time beside its first todo and its end time under its last, joined by a line. The block on now has an accent line with a dot that moves down it; between blocks, a line across the list marks the time now. Empty sections are hidden. Things ticked off today stay where they are, struck through, until the next day.
- **Upcoming:** future days, grouped by date ("Tomorrow · Wed 2 Dec", "Fri 11 Dec"), with timed todos first and their time as the label, then future weeks ("Next week", "Week of 14 Dec") and months ("January"). Deadlines live in Due, not here.
- **Someday:** todos with no "when".
- **Done:** ticked-off todos, newest first, grouped by the day they were done.
- **Tags:** every `#tag` on the list, with its count of open todos. Click one to open its own page, titled "#kanhwa" with how many are left to do. It lists all that tag's todos: Today (with each one's block or "from" as its label), then later days, weeks and months, then Someday, then Done. The add field is there too, and a todo added there gets the tag. Rows on a tag page can't be dragged; reorder them on their own screen.

### Look

- Quiet and minimal, like a page of paper. There's no title bar: the window buttons sit over a light sidebar, and the window moves by dragging its top edge.
- Large bold screen titles, with today's full date under "Today". Small grey section titles. Rows separated by hairlines.
- Three themes, picked in Settings, each with a light and dark version:
  - **Papyrus** (the default): paper #F2E8D0 with dark brown text in light mode, deep brown #221E17 with cream text in dark mode.
  - **Plain:** white and grey, like Apple's own apps.
  - **Slate:** cool blue-grey.
- A tone for the accent, also in Settings: Sepia (the default), Terracotta, Olive, Ink, or System (the accent color chosen in System Settings). Tones are dark in light mode, with white on them, and light in dark mode, with the background color on them. Every theme and tone meets 4.5:1 contrast for text, and 3:1 for circles.
- The list is up to 960 points wide. On Today the add field sits on the right of the title and date, when the window is wide enough, so the todos start higher up. It takes the room beside them (up to 600 points), so it grows when the sidebar is hidden.
- Text in Source Serif 4, built into the app (SIL Open Font License, in `crates/todo-app/assets`), with the system font (SF Pro) for any character it lacks.
- Light or dark: Automatic (following the Mac), Light or Dark, picked in Settings. The tone only marks ticked-off circles, the add field, buttons and the time now; everything else is in the theme's quiet colors. Late deadlines are red.
- Selected rows and screens get a soft darker highlight.
- A todo's tags aren't shown in its text, but in grey on the right of its row, before its label. On a tag's page that tag is left off.
- Times follow the Mac's 12- or 24-hour setting.

### In the app

- **Add:** a field at the top of Today, beside the title. Return adds to Today. A menu beside it picks another "when": Today, Tomorrow, This week, Next week, This month, Next month, By a date…, Someday. Starting with a time puts it in a block: "9:30 Call the dentist", "9-11 Reply to Sam", "2pm gym". The menu shows the time it read. A time needs a colon or am/pm, so "2 eggs" stays as typed; in a range like "9-11" plain numbers are fine. Without am or pm, 1 to 6 means the afternoon ("2-4" is 14:00–16:00), unless written with a leading zero.
- **Time:** right-click → Time lists today's blocks, Other Time… (type a time or block) and No Time.
- **Order:** drag a todo up or down within its section, or into another block (which gives it that block's time) or Anytime (which takes its time away). ⌥⌘↑ and ⌥⌘↓ move the selected todo within its section.
- **Tick off:** click the circle, or press Space on the selected row.
- **Move:** right-click → Move to, with the same choices as the add menu.
- **Edit:** double-click a row, or press Return, to change its text or note. Return saves (⌘Return from the note), Esc cancels.
- **Delete:** ⌫, with Undo (⌘Z) and Redo (⇧⌘Z). Undo also covers adding, ticking off, moving, times, reordering and editing. It works in the empty add field too, right after adding.
- **Keys:** ⌘N jumps to the add field. ⌘1 to ⌘4 switch screens. ↑ and ↓ select a row, Esc clears the selection. ⌃⌘S hides or shows the sidebar. ⌘, opens Settings.
- **Settings:** the appearance (Automatic, Light, Dark), the theme and the tone, shown as a segmented control, small pictures and colors. Changes show straight away. They're saved in `~/Library/Application Support/Todo/settings.txt` (or `.todo-settings.txt` in the `TODO_DIR` folder), with whether the sidebar is showing; never in the list.

### With Claude or Codex

The list lives in the repo folder, next to the code, so one Claude or Codex chat opened there can change it directly. It's in `.gitignore`, so your todos never end up on GitHub:

```
~/Code/GitHub/todo/
  todos.md     the list
  AGENTS.md    how agents should handle the list, and the code (Codex reads this)
  CLAUDE.md    one line, @AGENTS.md, so Claude Code reads the same rules
```

(It started in `iCloud Drive/Todo`, but agents there couldn't write to it from their own folder, and Codex fell back to clicking around the app.)

What `AGENTS.md` tells the agent:

- Most of the time the person wants to talk about their todos; only change the code when they ask.
- Change the list by editing `todos.md` directly, never through the app or the mouse.
- Talk and brainstorm freely. Nothing in the file changes while you're brainstorming.
- Before changing the file, show exactly what will change, like "Add: Call the dentist · Tue 1 Dec" or "Move: Clean the car → next week", and only change it after a yes.
- Turn relative dates into real ones using today's date, and say the date back.
- Only touch the lines being changed. Never reformat the rest, only reorder when asked, and keep done todos.
- How to write times and blocks of time, and that the order of lines in a block is the order to do them.
- If something is unclear, ask.

## Technical spec

### Stack

- Rust (stable, 2024 edition) with egui, through `eframe`. Mac only for now, macOS 26 and later.
- Why egui and not SwiftUI: most todos will come in through Claude or Codex, so the app is mainly for seeing the list and ticking things off. egui keeps that to one language, one project and `cargo run`, with no Xcode. The trade-off is that egui draws its own controls, so the app looks like a tidy tool rather than an Apple app. It uses Source Serif 4, built in with `include_bytes!`, with the Mac's system font (`/System/Library/Fonts/SFNS.ttf`) behind it, and follows light and dark mode.
- Three dependencies: `eframe` for the window, `chrono` for dates and `notify` for watching the folder. The "By a date…" calendar is a small one built into the app.
- A Cargo workspace with two crates:
  - **`todo-core`**, a library: the file format and the date rules, with no UI, so `cargo test` runs in seconds.
  - **`todo-app`**, the app (the `todo` binary): screens, the store, undo and file watching.
- Tests use Rust's built-in tests and live in `todo-core`.
- Setting `TODO_APPEARANCE` to `light` or `dark` forces that appearance, and `TODO_CLOCK` to `12` or `24` forces the time format, for checking both.
- Not on the Mac App Store. Run it with `cargo run` while building it. `scripts/bundle.sh` builds `Todo.app`, signed to run locally, to copy into Applications.
- The menu bar only has the app menu (Hide, Quit). The shortcuts work without an Edit menu.

### File format

```
- [ ] Call the dentist @day:2026-12-01
- [ ] Reply to Sam @day:2026-11-27
- [ ] Write the plan @day:2026-12-01 @at:09:00-11:00
- [ ] Clean the car @week:2026-11-30
- [ ] Sort out insurance @month:2026-12
- [ ] Submit visa form @by:2026-12-05
    Needs the passport photo first
- [ ] Learn Rust
- [x] Buy milk @day:2026-11-30 done:2026-11-30
```

- A todo is a line that starts with `- [ ] ` (open) or `- [x] ` (done).
- The "when" tag, the time tag and the `done:` tag go at the end of the line, separated by spaces, in any order (the app writes them in that order). A todo has at most one "when" tag and one time tag.
- A time tag is `@at:HH:MM` or `@at:HH:MM-HH:MM`, 24-hour, with the end after the start. It only counts with `@day:`; on other todos it's kept but ignored.
- Lines indented under a todo are its note. The app writes 4 spaces, but any indent counts. A blank line ends the note.
- Anything else, such as headings, blank lines or plain text, is ignored by the app and kept exactly as it is.
- Within a section, todos show in file order, so moving a line reorders it. On later days in Upcoming, timed todos come first, in time order. New todos go at the end of the file.
- A todo with a broken tag, like `@day:2026-13-40` or `@at:25:00`, or with two "when" or time tags, shows in Someday with a warning mark. Its line is never rewritten or dropped on its own. Ticking it off keeps the broken tag; moving it replaces it.
- A word like `#kanhwa` in the text is a tag: `#`, a letter, then letters, digits, `-` or `_`. Tags are matched ignoring case. `#3` isn't a tag. They go before the "when" tag, since tags only count at the end of the line: `- [ ] Release the app #kanhwa @day:2026-12-05`.
- `- [X] ` (capital X) also counts as done.
- UTF-8, with Unix line endings.

### Reading and saving

- The parser turns the file into a list of lines. Each line is either a todo (keeping its original text) or "other".
- Saving writes the lines back. Lines the app didn't change come out byte for byte the same.
- Every change the app makes is "replace the line whose text was X with Y", an insert or delete, or "move the line whose text was X to just before or after the line whose text is Y" (with its note). Dragging into another block is a replace and a move together, made as one. Right before saving, the app re-reads the file, finds that line by its text, applies the change and writes. A change an agent made a second earlier isn't lost.
- If the line can't be found because an agent changed or removed it, the app reloads and shows a short "That todo changed, try again".
- Writes are atomic: write a hidden temporary file (`.todos.md.tmp`) in the same folder, then rename it over `todos.md`. Agents write the file directly too.

### The list folder

- The repo folder the app was built from, worked out at build time. If the folder moves, rebuild the app.
- Setting `TODO_DIR` points the app at another folder, so development and tests never touch the real list.
- On start, the app creates an empty `todos.md` if there isn't one. It never overwrites a file that's already there.

### Noticing changes

- Watch the folder, not just the file, with `notify` (FSEvents on the Mac). Agents and editors often save by replacing the file, which a watch on the file alone misses.
- Also re-read when the window comes to the front.
- Wait about 200 ms after a change before reloading, and skip reloads that are only the app's own writes (same contents).
- Reloads read the file in the background and hand it to the screen, so a slow read never freezes the window. The app shows "Loading…" until the first read is done.
- Check the time at each new minute and when the window comes to the front, so the now line moves, blocks end on time, and a new day shows soon after midnight or after waking from sleep. A timer set for midnight would run late after sleep.

### Date rules

- One pure function in `todo-core`: given all todos and the date and time now, it returns each screen's sections, with each row's label. Everything date-related lives here. Only the app asks the clock.
- Weeks follow ISO, starting Monday. The tag is the Monday's date. A tag that isn't a Monday counts as the week containing that date.
- Tests cover: rolling over across days, weeks and months; the year boundary (a week running from 28 Dec to 3 Jan); month lengths and leap years; labels ("from Fri" against "from 3 Nov"); todos done today staying visible; broken lines kept intact; saving an untouched file back byte for byte; blocks of time and "not done"; reading typed times; and moving lines with their notes, with undo.

### Store

- A `Store` in `todo-app` holds the current lines, today's date and the computed sections. It has add, tick off, move, edit and delete.
- egui has no built-in undo for app actions, so the store keeps its own. Each change it makes is a replace, insert, delete or move, which can be reversed. ⌘Z undoes and ⇧⌘Z redoes. Undo goes through the same "find the line by its text" step, so if an agent has changed that line since, it says so instead of guessing.

### Repo

- `~/Code/GitHub/todo`, with a private GitHub repo.

```
Cargo.toml          the workspace
crates/todo-core/   the file format and date rules, with tests
crates/todo-app/    the app
AGENTS.md           how agents handle the list and the code; CLAUDE.md points to it
todos.md            the list, in .gitignore
scripts/bundle.sh   builds Todo.app
docs/spec.md        this file
README.md
```

- CI can come later. `todo-core` has nothing Mac-specific, so its tests could run on GitHub's cheaper Linux runners. Run them locally to start with.

### Not in the first version

Repeating todos, a menu bar icon, an Edit menu, an app icon, notifications, an iPhone app, dragging todos between screens or into a new block, understanding typed phrases like "tomorrow" inside the add field (times are understood), and archiving old done todos (later, perhaps: move ones done more than 30 days ago into `archive.md`).

### Build order

1. `todo-core`: the file format and the date rules, with tests.
2. The app shows the list file, read-only, and reloads when it changes.
3. Tick off, add, move, edit, delete and undo.
4. The list folder and `AGENTS.md`; then try a real session with Claude and with Codex.
5. Upcoming, Someday and Done screens, the keyboard shortcuts, and `Todo.app`.
