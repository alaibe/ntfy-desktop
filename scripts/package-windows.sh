#!/bin/bash
# Builds the installer and the update zip into dist/. Runs in Git's bash on Windows, with Rust and Rune's CLI (see
# README.md, Package).
# RUNE names the CLI when it isn't on PATH.

set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(scripts/version.sh)

cargo build --release --locked -p ntfy-desktop
"${RUNE:-rune}" bundle --bin-path "${CARGO_TARGET_DIR:-target}/release/ntfy-desktop.exe" \
    --icon assets/icon.ico --format win-zip,win-setup
# Rune leaves the version out.
for file in windows-x86_64-setup.exe windows-x86_64.zip; do
    mv "dist/ntfy-desktop-$file" "dist/ntfy-desktop-$VERSION-$file"
done
ls -l dist
