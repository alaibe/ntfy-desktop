# ntfy desktop

A menu-bar client for ntfy: one small panel, no main window. Rust, drawn with Rune (`github.com/anomalyco/rune`), which
is young: read its source at the revision `Cargo.toml` pins rather than its README.

`crates/ntfy-core` holds the protocol, connections, history and settings, with no UI. `crates/ntfy-desktop/src` is the
app, and everything the user does goes one way round it:

- `commands.rs`: the `Command` enum, one entry per thing the user can do. Buttons, keys and the tray menu send one to
  `Ui::run`, which calls the state. A new action starts here.
- `state/`: the `Ui` struct and what changes it, one module per subject. Events from the network, timers and
  notifications call it directly.
- `views/`: one module per page, drawn from the state. `components/`: the pieces they share, which never change the
  state themselves.
- `cli.rs`: the commands for a terminal, which run without the UI. They never write the settings or the history, which a
  running app would overwrite: `subscribe` leaves the app a request file, which `Services::watch_requests` finds.
- `theme.rs`: colours, type and fonts. `services.rs`: disk, network, credentials and the panel's window. `tray.rs`: the
  menu-bar item. `updates.rs`: the updater and Windows' setup. `feedback.rs`: the GitHub forms. `usage.rs`
  and `error_reports.rs`: what the developer is sent.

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

- CI lints and tests on Linux and Windows and never opens the app, so the macOS code is checked only on this Mac. A
  release also installs, starts and removes the app on Windows (`scripts/check-setup.ps1`).
- Look at a UI change: `cargo run -p ntfy-desktop -- --snap <file>.png --scene <scene>` draws one of the
  `SCENES` in `state/demo.rs` without a window. A new page gets a scene, which the tests then draw too.
- Run the app with `NTFY_DESKTOP_DATA=<folder>`, so it never touches the real profile. macOS shows notifications only
  from an app bundle: see the README's Package section.
- The nightly releases main once `update-key.pub` holds a key, so every commit on main passes these.

## Rules

- It is a menu-bar app and stays small: no main window, sidebar, status bar or command palette.
- It starts with no servers. Topics and messages go only to those the user added; besides them it contacts GitHub for
  updates, and stats.laibe.cc and errors.laibe.cc until the user turns those off.
- Usage statistics name a page and nothing in it; error reports hold a panic's place and never its message. A change to
  what either sends also changes the README's Privacy section.
- `usage-vectors.json` is a byte-for-byte copy of the file Kestrel, Grenier and Statim share: replace it when theirs
  changes, never edit it here.
- Passwords and tokens go to the system's credential store, never into the settings file or a log.
- Every Rune crate in `Cargo.toml` shares one `rev`; the README's `cargo install` line names the same one.
- `crates/ntfy-desktop/update-key.pub` is what installed apps trust: once a release has shipped, never change it.
- The build number is the commit count, and the updater refuses a lower one: never rewrite main's history.
- Delete obsolete code outright, with no compatibility layer.
- A comment is one short line that says why, or there is none.

## Design

- It follows the design system in `../design` as of 2026-12-01 with the `phosphor` accent, cut down to one panel.
  Before a UI change, read its `principles.md` and the component pages it touches.
- `theme.rs` copies the values of the system's `tokens/tokens.css`: change a value there first.
- JetBrains Mono for the interface, Inter for messages. Icons are Lucide (`icons.rs`).
- `packaging/nfpm.yaml` describes the deb, rpm and Arch package. Rune loads its libraries when it starts, so their
  dependencies are listed there by hand.
- The tray icons are `assets/tray/*.svg`. After changing `assets/ntfy-desktop.svg` or `-flat.svg`, run
  `assets/generate.sh`.
- `screenshots/panel.png` is the README's: `--snap screenshots/panel.png --scene feed` after a visible change.
