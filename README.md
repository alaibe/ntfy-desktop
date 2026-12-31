# ntfy desktop

Your [ntfy](https://ntfy.sh) messages as native notifications, on macOS, Windows and Linux. It is for anyone who uses
ntfy.sh or hosts an ntfy server. Your topics sit in one small panel, under a bell in the menu bar. Free and open source.

<img src="screenshots/panel.png" width="380" alt="The panel: messages from three topics, two of them unread, one with action buttons">

- Notifications with ntfy's action buttons
- A minimum priority and mute per topic, and a snooze for everything
- A local message history with unread counts, and a box to publish from
- Password or access-token sign-in, kept in the system's credential store
- A command line to publish, read messages and add topics
- `ntfy://server/topic` links that fill in the "Add topic" page

It starts with no server: your topics and messages go only to the servers you add.

## Install

**macOS 13 or later**, Apple silicon or Intel:

```bash
brew install --cask alaibe/tap/ntfy-desktop
```

Or [download the disk image](https://ntfy-desktop.laibe.cc/download).

The app is signed but not notarized yet, so macOS refuses to open it the first time. Go to System Settings › Privacy &
Security and click Open Anyway.

**Windows 10 or later**, 64-bit: [download the installer](https://ntfy-desktop.laibe.cc/download). It installs for your
account only. It has no Windows signature: if SmartScreen stops it, click More info, then Run anyway.

**Linux**, x86_64 or arm64, with glibc 2.31 or later and a system tray (GNOME needs an extension for one).
[Downloads](https://ntfy-desktop.laibe.cc/download):

- AppImage
- deb
- rpm
- Arch package
- `.tar.gz`

The [guide](https://ntfy-desktop.laibe.cc/guide) covers the rest.

## Usage

Click the bell, then `+` to add a topic. The page suggests `https://ntfy.sh`, the public server, and takes any other.

With several topics, pick one to see only its messages. The buttons at the top mute it, mark its messages read or delete
them. Under "All", the last two apply to every topic. Deleting can't be undone.

To mute a topic for only 1 or 8 hours, open it in Settings.

A server without a sign-in goes away with its last topic. Remove the others in Settings.

- `N` adds a topic.
- `⌘,` (`Ctrl+,` on Windows and Linux) opens Settings.
- `Esc` goes back, then closes the panel.

### Command line

```bash
ntfy-desktop topics                                          # the topics the app has
ntfy-desktop publish builds "Build finished" --title CI --priority 4 --tags tada
ntfy-desktop publish builds "Tests failed" --click https://ci.example.com/7  # clicking the message opens the page
make 2>&1 | tail -n 5 | ntfy-desktop publish ntfy.sh/builds  # text from a pipe
ntfy-desktop messages builds --since 2h --unread             # what arrived; --json for scripts
ntfy-desktop subscribe ntfy.sh/my-topic                      # adds a topic to the app
```

- `publish` sends to a topic you added, with its server's saved sign-in, even when the app isn't running.
- `messages` shows what the app has received and leaves it unread.
- `subscribe` is done by the app, at its next start if it isn't running.

Name the server when several have the topic: `ntfy.sh/builds`.

Exit codes: 0 for success, 1 for failure, 2 for wrong arguments.

On macOS the command is `/Applications/ntfy desktop.app/Contents/MacOS/ntfy-desktop`, which Homebrew also puts on your
`PATH`. On Windows, use a pipe, or the terminal shows no output and doesn't wait: `ntfy-desktop topics | more`.

### Files

Settings and messages are in:

- macOS: `~/Library/Application Support/cc.laibe.ntfy-desktop`
- Windows: `%APPDATA%\cc.laibe.ntfy-desktop`
- Linux: `~/.local/share/ntfy-desktop`

To report a problem or suggest a feature, use the buttons at the end of Settings, or
[open an issue](https://github.com/alaibe/ntfy-desktop/issues/new/choose).

## Privacy

Released builds send the developer two things, each with its own switch in Settings and never anything you write or
read:

- **Usage statistics**, to stats.laibe.cc: which of the panel's pages you open ("Feed", "Topic", never its name), the
  display's size, the app's version and the system's name, under a random id that changes every month.
- **Error reports**, to errors.laibe.cc: the file, line and column where the app failed, its version, and the system's
  name, version and processor type. Never the error's message.

They also ask GitHub for the newest version once a day. The feedback buttons open a GitHub form in your browser, with the
app's version and the system's name in its address.

## Development

Written in Rust with [Rune](https://github.com/anomalyco/rune). `rust-toolchain.toml` names the version of Rust. Linux
also needs a C toolchain, `cmake`, `clang` and `pkg-config`.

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

The app lands in `dist/`, signed ad hoc. These scripts make a release's files:

- `scripts/package-macos.sh`: the universal app, its DMG and its update zip. It needs
  `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.
- `scripts/package-linux.sh`, on x86_64 Linux with cmake: every Linux file, for both processors. It downloads its other
  tools.
- `scripts/package-windows.sh`, on Windows: the installer and the zip.

### Updates

The app looks at the newest GitHub release a minute after launch and then every day. It downloads a new version in the
background and installs it when you choose "Restart to update" in the tray menu or "Restart" in Settings.

An update must be signed with the key whose public half is `crates/ntfy-desktop/update-key.pub`, and on macOS by the
same Apple team. While that file is empty, the app never checks.

Exceptions:

- A deb or rpm opens the new package's download instead.
- The Arch package and the `.tar.gz` don't update.
- A debug build checks only a test feed, set by `NTFY_DESKTOP_UPDATE_FEED` and `NTFY_DESKTOP_UPDATE_KEY`.

### Releases

`.forgejo/workflows/nightly.yml` tags `v<version>` every morning when main has changed the app since the last release.
If that tag exists, it moves the patch version first.

For another version, set it in `Cargo.toml` and run `cargo check`, so `Cargo.lock` follows. Then push the commit and its
tag.

The tag starts `release.yml`. It publishes the files for each system, `SHA256SUMS` and `latest.json` (the updater's
list) on GitHub, then moves the Homebrew cask. Run by hand, it stops at a draft.

A release needs these in place:

- the main repository's push mirror, which sends GitHub every push and tag: the release waits for its tag there
- the `RELEASES_TOKEN` Actions secret, which can write to `alaibe/ntfy-desktop`
- the `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` and `APPLE_SIGNING_IDENTITY` Actions secrets, which sign the Mac
  app
- the `UPDATE_SIGNING_KEY` Actions secret, the private half of `crates/ntfy-desktop/update-key.pub`. Keep a copy of it:
  without it, installed apps can't be updated. `rune-update-sign keygen --out <file>` (from Rune's `rune-update`, feature
  `manifest-sign`) made the pair.

## License

[MIT](LICENSE). The emoji table, fonts and icons have licences of their own, in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Inspired by [ntfy-macos](https://github.com/cmer/ntfy-macos).
