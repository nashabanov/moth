#!/bin/sh
# Check the same pair of assets that the tag workflow retains for internal testing.
set -eu
dist=${1:?pass the distribution directory}
version=${2:?pass the expected version}
zip="$dist/Moth-$version-macos-arm64.zip"
test -f "$zip" || { echo "Missing versioned menu ZIP" >&2; exit 1; }
test -f "$zip.sha256" || { echo "Missing menu checksum" >&2; exit 1; }
tests/packaging/macos-menu.sh "$zip" --standard
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp "$zip" "$zip.sha256" "$stage/"
copy="$stage/$(basename "$zip")"
printf 'changed' >> "$copy"
if tests/packaging/macos-menu.sh "$copy" --standard >"$stage/result" 2>&1; then
    echo "Modified archive passed verification" >&2
    exit 1
fi
grep -q 'Checksum mismatch' "$stage/result"
