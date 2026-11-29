# Todo — spec

Last updated 29 Nov 2026. "Todo" is a working name; rename any time.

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

### Rolling over

Nothing undone disappears. It stays in view until you tick it off or move it.

- A day todo whose day has passed shows in Today, labelled with its original day: "from Fri", or "from 3 Nov" once it's more than 6 days old.
- A week todo carries into This week: "from last week", "from 2 weeks ago".
- A month todo carries into This month: "from November".
- A deadline stays in Due: "4 days left", "due tomorrow", "due today", "1 day late", "2 days late".

This is worked out when the list is shown. The file keeps the original date, so you can see how long something has slid. Moving a todo changes its date.

A new day starts at midnight, local time. Weeks start on Monday.

### Screens

A sidebar with Today, Upcoming, Someday and Done.

```
Today
Tuesday 1 December
  +  New todo                   Today ⌄
  ○ Call the dentist
  ○ Reply to Sam                from Fri
Due
  ○ Submit visa form            4 days left
This week
  ○ Clean the car
This month
  ○ Sort out insurance
```

- **Today:** the sections above. Empty sections are hidden. Things ticked off today stay where they are, struck through, until the next day.
- **Upcoming:** future days, grouped by date ("Tomorrow · Wed 2 Dec", "Fri 11 Dec"), then future weeks ("Next week", "Week of 14 Dec") and months ("January"). Deadlines live in Due, not here.
- **Someday:** todos with no "when".
- **Done:** ticked-off todos, newest first, grouped by the day they were done.

### Look

- Quiet and minimal, close to Apple's own apps. There's no title bar: the window buttons sit over a light sidebar, and the window moves by dragging its top edge.
- Large bold screen titles, with today's full date under "Today". Small grey section titles. Rows separated by hairlines.
- The Mac's system font (SF Pro).
- Follows light and dark mode, and the accent color chosen in System Settings. The accent only marks ticked-off circles, the add field and the Save button; everything else is grey. Late deadlines are red.
- Selected rows and screens get a soft grey highlight.

### In the app

- **Add:** a field at the top of Today. Return adds to Today. A menu beside it picks another "when": Today, Tomorrow, This week, Next week, This month, Next month, By a date…, Someday.
- **Tick off:** click the circle, or press Space on the selected row.
- **Move:** right-click → Move to, with the same choices as the add menu.
- **Edit:** double-click a row, or press Return, to change its text or note. Return saves (⌘Return from the note), Esc cancels.
- **Delete:** ⌫, with Undo (⌘Z) and Redo (⇧⌘Z). Undo also covers adding, ticking off, moving and editing. It works in the empty add field too, right after adding.
- **Keys:** ⌘N jumps to the add field. ⌘1 to ⌘4 switch screens. ↑ and ↓ select a row, Esc clears the selection.

### With Claude or Codex

The list lives in its own folder, apart from the app's code, so your todos never end up on GitHub:

```
iCloud Drive/Todo/
  todos.md     the list
  AGENTS.md    how agents should handle the list (Codex reads this)
  CLAUDE.md    one line, @AGENTS.md, so Claude Code reads the same rules
```

The app creates this folder, with starter versions of these files, the first time it runs. The starters live in the repo under `Templates/`.

What `AGENTS.md` tells the agent:

- Talk and brainstorm freely. Nothing in the file changes while you're brainstorming.
- Before changing the file, show exactly what will change, like "Add: Call the dentist · Tue 1 Dec" or "Move: Clean the car → next week", and only change it after a yes.
- Turn relative dates into real ones using today's date, and say the date back.
- Only touch the lines being changed. Never reorder or reformat the rest, and keep done todos.
- If something is unclear, ask.

## Technical spec

### Stack

- Rust (stable, 2024 edition) with egui, through `eframe`. Mac only for now, macOS 26 and later.
- Why egui and not SwiftUI: most todos will come in through Claude or Codex, so the app is mainly for seeing the list and ticking things off. egui keeps that to one language, one project and `cargo run`, with no Xcode. The trade-off is that egui draws its own controls, so the app looks like a tidy tool rather than an Apple app. It uses the Mac's system font (`/System/Library/Fonts/SFNS.ttf`, falling back to egui's own) and follows light and dark mode.
- Three dependencies: `eframe` for the window, `chrono` for dates and `notify` for watching the folder. The "By a date…" calendar is a small one built into the app.
- A Cargo workspace with two crates:
  - **`todo-core`**, a library: the file format and the date rules, with no UI, so `cargo test` runs in seconds.
  - **`todo-app`**, the app (the `todo` binary): screens, the store, undo and file watching.
- Tests use Rust's built-in tests and live in `todo-core`.
- Setting `TODO_APPEARANCE` to `light` or `dark` forces that appearance, for checking both.
- Not on the Mac App Store. Run it with `cargo run` while building it. `scripts/bundle.sh` builds `Todo.app`, signed to run locally, to copy into Applications.
- The menu bar only has the app menu (Hide, Quit). The shortcuts work without an Edit menu.

### File format

```
- [ ] Call the dentist @day:2026-12-01
- [ ] Reply to Sam @day:2026-11-27
- [ ] Clean the car @week:2026-11-30
- [ ] Sort out insurance @month:2026-12
- [ ] Submit visa form @by:2026-12-05
    Needs the passport photo first
- [ ] Learn Rust
- [x] Buy milk @day:2026-11-30 done:2026-11-30
```

- A todo is a line that starts with `- [ ] ` (open) or `- [x] ` (done).
- The "when" tag and the `done:` tag go at the end of the line, separated by spaces. A todo has at most one "when" tag.
- Lines indented under a todo are its note. The app writes 4 spaces, but any indent counts. A blank line ends the note.
- Anything else, such as headings, blank lines or plain text, is ignored by the app and kept exactly as it is.
- Within a section, todos show in file order. New todos go at the end of the file.
- A todo with a broken tag, like `@day:2026-13-40`, or with two "when" tags, shows in Someday with a warning mark. Its line is never rewritten or dropped on its own. Ticking it off keeps the broken tag; moving it replaces it.
- `- [X] ` (capital X) also counts as done.
- UTF-8, with Unix line endings.

### Reading and saving

- The parser turns the file into a list of lines. Each line is either a todo (keeping its original text) or "other".
- Saving writes the lines back. Lines the app didn't change come out byte for byte the same.
- Every change the app makes is "replace the line whose text was X with Y", or an insert or delete. Right before saving, the app re-reads the file, finds that line by its text, applies the change and writes. A change an agent made a second earlier isn't lost.
- If the line can't be found because an agent changed or removed it, the app reloads and shows a short "That todo changed, try again".
- Writes are atomic: write a hidden temporary file (`.todos.md.tmp`) in the same folder, then rename it over `todos.md`. Agents write the file directly too, so nothing iCloud-specific is needed to read or write it.

### The list folder

- `iCloud Drive/Todo/`, which on disk is `~/Library/Mobile Documents/com~apple~CloudDocs/Todo/`.
- Setting `TODO_DIR` points the app at another folder, so development and tests never touch the real list.
- On start, the app creates the folder and any missing starter files from `Templates/`, which are built into the app. It never overwrites a file that's already there.
- If iCloud Drive is turned off, the app says so instead of putting the list somewhere else.

### Noticing changes

- Watch the folder, not just the file, with `notify` (FSEvents on the Mac). Agents and editors often save by replacing the file, which a watch on the file alone misses.
- Also re-read when the window comes to the front.
- Wait about 200 ms after a change before reloading, and skip reloads that are only the app's own writes (same contents).
- Reloads read the file in the background and hand it to the screen, so a slow read never freezes the window. If iCloud has offloaded the file to save space, reading it makes iCloud download it again, and the app shows "Loading…" meanwhile.
- Check the date once a minute and when the window comes to the front, so a new day shows soon after midnight or after waking from sleep. A timer set for midnight would run late after sleep.

### Date rules

- One pure function in `todo-core`: given all todos and today's date, it returns each screen's sections, with each row's label. Everything date-related lives here. Only the app asks the clock for today's date.
- Weeks follow ISO, starting Monday. The tag is the Monday's date. A tag that isn't a Monday counts as the week containing that date.
- Tests cover: rolling over across days, weeks and months; the year boundary (a week running from 28 Dec to 3 Jan); month lengths and leap years; labels ("from Fri" against "from 3 Nov"); todos done today staying visible; broken lines kept intact; and saving an untouched file back byte for byte.

### Store

- A `Store` in `todo-app` holds the current lines, today's date and the computed sections. It has add, tick off, move, edit and delete.
- egui has no built-in undo for app actions, so the store keeps its own. Each change it makes is a replace, insert or delete, which can be reversed. ⌘Z undoes and ⇧⌘Z redoes. Undo goes through the same "find the line by its text" step, so if an agent has changed that line since, it says so instead of guessing.

### Repo

- `~/Code/GitHub/todo`, with a private GitHub repo.

```
Cargo.toml          the workspace
crates/todo-core/   the file format and date rules, with tests
crates/todo-app/    the app
Templates/          AGENTS.md, CLAUDE.md and an empty todos.md, installed by the app
scripts/bundle.sh   builds Todo.app
docs/spec.md        this file
README.md
```

- CI can come later. `todo-core` has nothing Mac-specific, so its tests could run on GitHub's cheaper Linux runners. Run them locally to start with.

### Not in the first version

Repeating todos, a menu bar icon, an Edit menu, an app icon, notifications, an iPhone app, drag and drop, understanding typed phrases like "tomorrow" inside the add field, and archiving old done todos (later, perhaps: move ones done more than 30 days ago into `archive.md`).

### Build order

1. `todo-core`: the file format and the date rules, with tests.
2. The app shows the list file, read-only, and reloads when it changes.
3. Tick off, add, move, edit, delete and undo.
4. The list folder, the templates and `AGENTS.md`; then try a real session with Claude and with Codex.
5. Upcoming, Someday and Done screens, the keyboard shortcuts, and `Todo.app`.
