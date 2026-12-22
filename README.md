# ntfy desktop

A menu-bar client for [ntfy](https://ntfy.sh): one small panel under a bell. Written in Rust with
[Rune](https://github.com/anomalyco/rune) and inspired by [ntfy-macos](https://github.com/cmer/ntfy-macos).

- Topics on ntfy.sh and your own servers, with password or access-token sign-in
- Native notifications with action buttons, a minimum priority and mute per topic, and a snooze for everything
- A local message history with unread counts, and a box to publish from
- `ntfy://server/topic` links open the "Add topic" page filled in
- Keys: `N` adds a topic, `⌘,` opens settings, `Esc` goes back, then closes

It runs on macOS. On Linux it builds and its tests pass; on Windows it only type-checks. Neither has been used yet.

## Servers

The app starts with no servers. Adding a topic adds its server: the "Add topic" page suggests `https://ntfy.sh`, the
public one, and takes any other address. A server leaves the list with its last topic, unless it has a sign-in; then
remove it in Settings.

## Develop

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
NTFY_DESKTOP_DATA=/tmp/ntfy-dev cargo run -p ntfy-desktop
cargo run -p ntfy-desktop -- --snap feed.png --scene feed   # render a scene without a window
```

`crates/ntfy-core` holds the protocol, connections, history and settings. `crates/ntfy-desktop` holds the UI, tray and
notifications.

## Design

It follows the laibe design system as of 2026-12-01 (`git.laibe.cc/anthony/design`) with the `phosphor` accent, cut down
to one panel: no sidebar, status bar or command palette. `crates/ntfy-desktop/src/laibe.rs` copies the system's
`tokens/tokens.css`: change a value there first. The tray icons are `assets/tray/*.svg`. After changing the app icon,
`assets/ntfy-desktop.svg` or `-flat.svg`, run `assets/generate.sh`.

## Package

macOS shows notifications only from an app bundle. Install Rune's CLI at the revision in `Cargo.toml`, then:

```sh
cargo install --git https://github.com/anomalyco/rune --rev 2b197a435bddcf0d6968b157e743dd93c4a41fb9 rune-cli
rune bundle --icon assets/icon.icns --category public.app-category.utilities --sign-identity - --format app
```

The app lands in `dist/`, signed ad hoc.

## Data

Settings and messages are in `~/Library/Application Support/cc.laibe.ntfy-desktop` on macOS. Passwords and tokens are in
the system's credential store.

The emoji table, fonts and icons have their own licences: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## License

[MIT](LICENSE).
