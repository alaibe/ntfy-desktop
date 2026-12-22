#!/bin/bash
# Builds the AppImage, deb, rpm, Arch package and tar.gz for x86_64 and arm64 into dist/. Runs on x86_64 Linux with
# Rust, cmake and Rune's CLI (see README.md, Package).
#   scripts/package-linux.sh [x86_64|aarch64]...     both without arguments
# RUNE names the CLI when it isn't on PATH.

set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -sm)" = "Linux x86_64" ] || {
    echo "this runs on x86_64 Linux" >&2
    exit 1
}
[ $# -gt 0 ] || set -- x86_64 aarch64
RUNE=${RUNE:-rune}
VERSION=$(scripts/version.sh)
TARGET=${CARGO_TARGET_DIR:-target}
# The oldest C library the app starts with: Debian 11's and Ubuntu 20.04's.
GLIBC=2.31
export VERSION

TOOLS=$(mktemp -d)
trap 'rm -rf "$TOOLS"' EXIT

fetch() { # url, sha256, file
    curl -fsSL --retry 3 -o "$TOOLS/$3" "$1"
    echo "$2  $TOOLS/$3" | sha256sum -c --quiet -
}
GITHUB=https://github.com
fetch https://ziglang.org/download/0.17.1/zig-x86_64-linux-0.17.1.tar.xz \
    3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a zig.tar.xz
fetch $GITHUB/rust-cross/cargo-zigbuild/releases/download/v0.25.1/cargo-zigbuild-x86_64-unknown-linux-musl.tar.xz \
    20a4b392889ff06823585df5df214db0ba10d083763efe2aa52f097f3fbb6715 zigbuild.tar.xz
fetch $GITHUB/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz \
    494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15 nfpm.tar.gz
fetch $GITHUB/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 appimagetool
fetch $GITHUB/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d runtime-x86_64
fetch $GITHUB/AppImage/type2-runtime/releases/download/20251108/runtime-aarch64 \
    00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 runtime-aarch64
for name in zig zigbuild; do
    mkdir "$TOOLS/$name"
    tar -xJf "$TOOLS/$name.tar.xz" -C "$TOOLS/$name" --strip-components=1
done
tar -xzf "$TOOLS/nfpm.tar.gz" -C "$TOOLS" nfpm
chmod +x "$TOOLS/appimagetool"
export PATH="$TOOLS:$TOOLS/zig:$TOOLS/zigbuild:$PATH"
# appimagetool is an AppImage itself, and a container has no FUSE to mount it.
export APPIMAGE_EXTRACT_AND_RUN=1

mkdir -p dist
for arch in "$@"; do
    triple=$arch-unknown-linux-gnu
    rustup target add "$triple"
    cargo zigbuild --release --locked -p ntfy-desktop --target "$triple.$GLIBC"
    ARCH=$arch "$RUNE" bundle --bin-path "$TARGET/$triple/release/ntfy-desktop" --target "$triple" \
        --icon assets/icon.png --category Network --appimagetool "$TOOLS/appimagetool" \
        --appimage-runtime-file "$TOOLS/runtime-$arch" --format linux-dir,tar-gz,appimage
    case $arch in
        x86_64) export ARCH=amd64 ;;
        aarch64) export ARCH=arm64 ;;
    esac
    export TREE=dist/ntfy-desktop-linux-$arch
    for packager in deb rpm archlinux; do
        nfpm package --config packaging/nfpm.yaml --packager "$packager" --target dist/
    done
    # Rune leaves the version out.
    for kind in AppImage tar.gz; do
        mv "$TREE.$kind" "dist/ntfy-desktop-$VERSION-linux-$arch.$kind"
    done
done
ls -l dist
