#!/bin/bash
# Builds the universal app, its DMG and its update zip into dist/. Needs Rune's CLI (see README.md, Package).
#   scripts/package-macos.sh [identity] [keychain]     without an identity the app is signed ad hoc
# RUNE names the CLI when it isn't on PATH; BUILD is the build number, the commit count by default.

set -euo pipefail
cd "$(dirname "$0")/.."

IDENTITY=${1:--}
KEYCHAIN=${2:-}
RUNE=${RUNE:-rune}
BUILD=${BUILD:-$(git rev-list --count HEAD)}
VERSION=$(scripts/version.sh)
TARGET=${CARGO_TARGET_DIR:-target}
APP="dist/ntfy desktop.app"
# rune.toml's bundler asks for macOS 13.
export MACOSX_DEPLOYMENT_TARGET=13.0

sign() {
    local args=(--force --sign "$IDENTITY")
    [ "$IDENTITY" = - ] || args+=(--timestamp)
    [ -z "$KEYCHAIN" ] || args+=(--keychain "$KEYCHAIN")
    codesign "${args[@]}" "$@"
}

cargo build --release --locked -p ntfy-desktop --target aarch64-apple-darwin --target x86_64-apple-darwin
mkdir -p "$TARGET/universal"
lipo -create -output "$TARGET/universal/ntfy-desktop" \
    "$TARGET/aarch64-apple-darwin/release/ntfy-desktop" "$TARGET/x86_64-apple-darwin/release/ntfy-desktop"

"$RUNE" bundle --bin-path "$TARGET/universal/ntfy-desktop" --build-version "$BUILD" --min-macos 13.0 \
    --icon assets/icon.icns --category public.app-category.utilities --sign-identity - --format app
# Signed here and not by Rune, which can't be told which keychain holds the certificate.
sign --options runtime "$APP"
codesign --verify --strict "$APP"

ZIP="dist/ntfy-desktop-$VERSION-macos.zip"
DMG="dist/ntfy-desktop-$VERSION.dmg"
rm -f "$ZIP" "$DMG"
ditto -c -k --keepParent "$APP" "$ZIP"

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -quiet -volname "ntfy desktop" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
sign "$DMG"
ls -l "$ZIP" "$DMG"
