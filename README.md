# ntfy desktop

A menu-bar client for [ntfy](https://ntfy.sh): your topics in one small panel under a bell, and each message as a native
notification. It works with ntfy.sh and with servers you host, and starts with neither: your topics and messages go only
to the servers you add. Free and open source, written in Rust with [Rune](https://github.com/anomalyco/rune), and inspired by
[ntfy-macos](https://github.com/cmer/ntfy-macos).

<img src="screenshots/panel.png" width="380" alt="The panel: messages from three topics, two of them unread, one with action buttons">

- Password or access-token sign-in, kept in the system's credential store
- Notifications with ntfy's action buttons, a minimum priority and mute per topic, and a snooze for everything
- A local message history with unread counts, and a box to publish from
- `ntfy://server/topic` links open the "Add topic" page filled in

## Install

On macOS 13 or later, Apple silicon or Intel:

```bash
brew install --cask alaibe/tap/ntfy-desktop
```

Or [download the disk image](https://ntfy-desktop.laibe.cc/download). The app is signed but not notarized yet, so macOS
refuses to open it the first time: go to System Settings › Privacy & Security and click Open Anyway. The
[guide](https://ntfy-desktop.laibe.cc/guide) covers the rest.

There is no Linux or Windows release: the app runs on Linux, where only a container has tested it, and compiles for
Windows, where nobody has run it.

## Usage

Click the bell, then `+` to add a topic: the page suggests `https://ntfy.sh`, the public server, and takes any other
address. A server leaves the list with its last topic, unless it has a sign-in; then remove it in Settings.

`N` adds a topic, `⌘,` opens Settings, and `Esc` goes back, then closes the panel.

On macOS, settings and messages are in `~/Library/Application Support/cc.laibe.ntfy-desktop`.

## Privacy

Released builds send the developer two things, each with its own switch in Settings and never anything you write or
read:

- **Usage statistics**, to stats.laibe.cc: which of the panel's pages you open ("Feed", "Topic", never its name), the
  display's size, the app's version and the system's name, under a random id that changes every month.
- **Error reports**, to errors.laibe.cc: the file and line where the app failed, its version, and the system's name,
  version and processor type. Never the error's message.

They also ask GitHub for the newest version once a day.

## Development

Rust is the only requirement: `rust-toolchain.toml` names the version.

```bash
NTFY_DESKTOP_DATA=/tmp/ntfy-dev cargo run -p ntfy-desktop    # the app, on a profile of its own
cargo run -p ntfy-desktop -- --snap feed.png --scene feed    # one scene, drawn without a window
```

`AGENTS.md` lists the checks CI runs and how the code is laid out.

### Package

macOS shows notifications only from an app bundle. Install Rune's CLI at the revision in `Cargo.toml`, then package:

```bash
cargo install --git https://github.com/anomalyco/rune --rev 2b197a435bddcf0d6968b157e743dd93c4a41fb9 rune-cli
rune bundle --icon assets/icon.icns --category public.app-category.utilities --sign-identity - --format app
```

The app lands in `dist/`, signed ad hoc. `scripts/package-macos.sh` makes what a release ships: the universal app, its
DMG and its update zip. It needs `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

### Updates

On macOS the app looks at the newest GitHub release a minute after launch and then every day. It downloads a new version
in the background and installs it when you choose "Restart to update" in the tray menu or Settings. An update must be
signed with the key whose public half is `crates/ntfy-desktop/update-key.pub`, and by the same Apple team. While that
file is empty, and in debug builds, the app never checks; `NTFY_DESKTOP_UPDATE_FEED` and `NTFY_DESKTOP_UPDATE_KEY` point
a debug build at a test feed.

### Releases

`.forgejo/workflows/nightly.yml` tags `v<version>` every morning when main has changed the app since the last release,
moving the patch version first if that tag exists. For another version, set it in `Cargo.toml`, run `cargo check` so
`Cargo.lock` follows, and push the commit and its tag. The tag starts `release.yml`, which publishes the DMG, the update
zip and `latest.json` on GitHub, then moves the Homebrew cask. Run by hand, `release.yml` stops at a draft.

A release needs three things in place:

- the main repository's push mirror, which sends GitHub every push and tag: the release waits for its tag there
- the `RELEASES_TOKEN` Actions secret, which can write to `alaibe/ntfy-desktop`
- the `UPDATE_SIGNING_KEY` Actions secret, the private half of `crates/ntfy-desktop/update-key.pub`. Keep a copy of it:
  without it, installed apps can't be updated. `rune-update-sign keygen --out <file>` (from Rune's `rune-update`, feature
  `manifest-sign`) made the pair.

## License

[MIT](LICENSE). The emoji table, fonts and icons have licences of their own, in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
