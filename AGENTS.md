# ntfy desktop

A menu-bar client for ntfy: one small panel, no main window. Rust, drawn with Rune (`github.com/anomalyco/rune`), which
is young: read its source at the revision `Cargo.toml` pins rather than its README.

`crates/ntfy-core` holds the protocol, connections, history and settings, with no UI. In `crates/ntfy-desktop`,
`state.rs` holds the UI's state and every action, `view.rs` draws it, `services.rs` reaches disk, network, credentials
and notifications, `tray.rs` is the menu-bar item and `updates.rs` the updater.

## Checks

- Before you finish, run what CI runs on every push, from the repository root:

  ```bash
  cargo fmt --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked
  git grep -lE '^#!.*(bash|/sh)' | xargs shfmt -d -i 4 -ci -bn
  git grep -lE '^#!.*(bash|/sh)' | xargs shellcheck -S warning
  git grep -lE '^#!.*(bash|/sh)' | xargs -n 1 bash -n
  ```

- CI is Linux and never opens the app, so the macOS code is linted and tested only on this Mac.
- Look at a UI change: `cargo run -p ntfy-desktop -- --snap <file>.png --scene <scene>` draws one of `state.rs`'s
  `SCENES` without a window. A new page gets a scene, which the tests then draw too.
- Run the app with `NTFY_DESKTOP_DATA=<folder>`, so it never touches the real profile. macOS shows notifications only
  from an app bundle: see the README's Package section.
- The nightly releases main once `update-key.pub` holds a key, so every commit on main passes these.

## Rules

- It is a menu-bar app and stays small: no main window, sidebar, status bar or command palette.
- It starts with no servers and contacts only those the user added, plus GitHub for updates.
- Passwords and tokens go to the system's credential store, never into the settings file or a log.
- Every Rune crate in `Cargo.toml` shares one `rev`; the README's `cargo install` line names the same one.
- `crates/ntfy-desktop/update-key.pub` is what installed apps trust: once a release has shipped, never change it.
- The build number is the commit count, and the updater refuses a lower one: never rewrite main's history.
- Delete obsolete code outright, with no compatibility layer.
- A comment is one short line that says why, or there is none.

## Design

- It follows the laibe design system as of 2026-12-01 (`git.laibe.cc/anthony/design`) with the `phosphor` accent, cut
  down to one panel. Before a UI change, read its `principles.md` and the component pages it touches.
- `crates/ntfy-desktop/src/laibe.rs` copies the values of the system's `tokens/tokens.css`: change a value there first.
- JetBrains Mono for the interface, Inter for messages. Icons are Lucide (`icons.rs`).
- The tray icons are `assets/tray/*.svg`. After changing `assets/ntfy-desktop.svg` or `-flat.svg`, run
  `assets/generate.sh`.
- `screenshots/panel.png` is the README's: `--snap screenshots/panel.png --scene feed` after a visible change.
