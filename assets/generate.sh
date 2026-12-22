#!/bin/sh
# Makes icon.icns, icon.ico and icon.png from ntfy-desktop.svg and -flat.svg. Needs rsvg-convert, python3 and macOS's
# iconutil.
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

# Windows' icon fills its square. An .ico is a header, one 16-byte entry a size, then the PNGs.
for size in 16 24 32 48 64 256; do
    source=ntfy-desktop.svg
    [ "$size" -gt 32 ] || source=ntfy-desktop-flat.svg
    rsvg-convert -w $size -h $size "$source" -o "$set_dir/$size.png"
done
python3 - "$set_dir" <<'PY'
import struct, sys
sizes = [16, 24, 32, 48, 64, 256]
images = [open(f"{sys.argv[1]}/{size}.png", "rb").read() for size in sizes]
offset, entries = 6 + 16 * len(sizes), b""
for size, image in zip(sizes, images):
    entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset)
    offset += len(image)
with open("icon.ico", "wb") as ico:
    ico.write(struct.pack("<HHH", 0, 1, len(sizes)) + entries + b"".join(images))
PY
