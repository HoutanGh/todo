# Todo

A small Mac app for a day-by-day todo list. You can type into it, or open Claude or Codex in the list's folder, talk it through, and have the agent add or change things. The app reloads by itself when the file changes.

"Todo" is a working name. The design is in [docs/spec.md](docs/spec.md).

## Where the list lives

In this folder, next to the code:

```
todos.md     the list (in .gitignore, so it never goes to GitHub)
AGENTS.md    how agents should handle the list, and the code (Codex reads this)
CLAUDE.md    one line, @AGENTS.md, so Claude Code reads the same rules
```

The app reads the `todos.md` in the folder it was built from, and creates an empty one if there isn't one. If you move this folder, rebuild the app.

To add todos by talking, open a Claude Code or Codex chat in this folder. The agent brainstorms with you, shows the exact changes, and only writes to `todos.md` after you say yes. It edits the file directly, and the app updates by itself.

## Building

Needs Rust (`brew install rustup`, then `rustup default stable`).

```bash
cargo test -p todo-core
```

```bash
cargo run -p todo-app
```

```bash
./scripts/bundle.sh
```

The last one builds `dist/Todo.app`. Copy it into Applications to keep it:

```bash
cp -R dist/Todo.app /Applications/
```

While working on the app, set `TODO_DIR` to point it at another folder, so it never touches the real list:

```bash
TODO_DIR=/tmp/todo-test cargo run -p todo-app
```

`TODO_APPEARANCE=light` or `TODO_APPEARANCE=dark` forces an appearance, and `TODO_CLOCK=12` or `TODO_CLOCK=24` forces the time format, for checking both.

## Layout

- `crates/todo-core`: the file format, dates, times and blocks, with tests. No UI.
- `crates/todo-app`: the egui app: screens, the look (`theme.rs`), the store, undo and file watching.
- `scripts/bundle.sh`: builds `Todo.app`.
