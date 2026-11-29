# Todo

A small Mac app for a day-by-day todo list. You can type into it, or open Claude or Codex in the list's folder, talk it through, and have the agent add or change things. The app reloads by itself when the file changes.

"Todo" is a working name. The design is in [docs/spec.md](docs/spec.md).

## Where the list lives

```
iCloud Drive/Todo/
  todos.md     the list
  AGENTS.md    how agents should handle the list (Codex reads this)
  CLAUDE.md    one line, @AGENTS.md, so Claude Code reads the same rules
```

The app creates this folder and these files the first time it runs, from [`Templates/`](Templates). It never overwrites files that are already there. Your todos stay in iCloud Drive and never end up in this repo.

To add todos by talking, open a Claude Code or Codex session in `iCloud Drive/Todo` (on disk: `~/Library/Mobile Documents/com~apple~CloudDocs/Todo`). The agent brainstorms with you, shows the exact changes, and only writes after you say yes.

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

`TODO_APPEARANCE=light` or `TODO_APPEARANCE=dark` forces an appearance, for checking both.

## Layout

- `crates/todo-core`: the file format and date rules, with tests. No UI.
- `crates/todo-app`: the egui app: screens, the look (`theme.rs`), the store, undo and file watching.
- `Templates/`: the starter files the app installs in the list folder.
- `scripts/bundle.sh`: builds `Todo.app`.
