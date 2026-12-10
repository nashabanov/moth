#!/bin/sh
# Exercise the release entry point, including its embedded helper identity.
set -eu
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
if [ "$#" -eq 0 ]; then
    scripts/package-macos.sh "$out"
else
    cp "$1"/*.tar.gz "$1"/*.sha256 "$out/"
fi
cd "$out"
set -- moth-*-macos-arm64.tar.gz
test "$#" -eq 1
archive=$1
shasum -a 256 -c "$archive.sha256"
tar -xzf "$archive"
bundle=${archive%.tar.gz}
test -x "$bundle/moth"
test -x "$bundle/moth-tunnel-helper"
digest=$(shasum -a 256 < "$bundle/moth-tunnel-helper")
LC_ALL=C grep -aFq "${digest%% *}" "$bundle/moth"
"$bundle/moth" tunnel --help >/dev/null
