#!/bin/sh
# Makes icon.icns and icon.png from ntfy-desktop.svg and -flat.svg. Needs rsvg-convert and macOS's iconutil.
set -eu
cd "$(dirname "$0")"
set_dir=$(mktemp -d)/icon.iconset
mkdir "$set_dir"
render() { # pixels, file: the tile fills 824 of 1024, Apple's icon grid
    tile=$(($1 * 824 / 1024))
    source=ntfy-desktop.svg
    [ "$1" -gt 32 ] || source=ntfy-desktop-flat.svg
    rsvg-convert -w "$tile" -h "$tile" --page-width "$1" --page-height "$1" \
        --left $((($1 - tile) / 2)) --top $((($1 - tile) / 2)) "$source" -o "$2"
}
for size in 16 32 128 256 512; do
    render $size "$set_dir/icon_${size}x$size.png"
    render $((size * 2)) "$set_dir/icon_${size}x$size@2x.png"
done
iconutil -c icns "$set_dir" -o icon.icns
rsvg-convert -w 512 -h 512 ntfy-desktop.svg -o icon.png
