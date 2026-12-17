#!/bin/sh
# A checksum for a different file must never authorize extraction.
set -eu
dist=${1:?pass an archive directory}
version=${2:?pass the expected version}
name=moth-$version-macos-arm64.tar.gz
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp "$dist/$name" "$dist/$name.sha256" "$stage/"
printf 'unrelated' > "$stage/other.sha256"
(cd "$stage" && shasum -a 256 other.sha256 > "$name.sha256")
reject() {
    if sh tests/packaging/macos-archive.sh "$stage" >"$stage/result" 2>&1; then
        echo "Unverified archive passed verification" >&2
        exit 1
    fi
    grep -q 'Checksum mismatch' "$stage/result"
}
reject
cp "$dist/$name.sha256" "$stage/"
printf 'changed' >> "$stage/$name"
reject
sh tests/packaging/macos-archive.sh "$dist"
