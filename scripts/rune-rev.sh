#!/bin/bash
# Prints the Rune revision the app is built with, from Cargo.toml.
set -euo pipefail
rev=$(sed -n 's/^rune = .*rev = "\([0-9a-f]*\)".*/\1/p' "$(dirname "$0")/../Cargo.toml")
[ -n "$rev" ] || {
    echo "no Rune revision in Cargo.toml" >&2
    exit 1
}
echo "$rev"
