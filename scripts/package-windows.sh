#!/bin/bash
# Builds a release's Windows files into dist/, in Git's bash: see README.md, Package.
# RUNE names Rune's CLI when it isn't on PATH.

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
