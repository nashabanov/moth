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
license="$PWD/LICENSE"
cd "$out"
set -- moth-*-macos-arm64.tar.gz
test "$#" -eq 1
archive=$1
digest=$(shasum -a 256 < "$archive")
if ! printf '%s  %s\n' "${digest%% *}" "$archive" | cmp -s - "$archive.sha256"; then
    echo 'Checksum mismatch or missing SHA-256 file' >&2
    exit 1
fi
tar -xzf "$archive"
bundle=${archive%.tar.gz}
cmp "$license" "$bundle/LICENSE"
test -x "$bundle/moth"
test -x "$bundle/moth-tunnel-helper"
digest=$(shasum -a 256 < "$bundle/moth-tunnel-helper")
LC_ALL=C grep -aFq "${digest%% *}" "$bundle/moth"
"$bundle/moth" tunnel --help >/dev/null
version=${bundle#moth-}
version=${version%-macos-arm64}
test "$("$bundle/moth" --version)" = "moth $version"
for binary in moth moth-tunnel-helper; do
    test "$(lipo -archs "$bundle/$binary")" = arm64
done
for guide in installation getting-started usage commands terminal-dashboard diagnostics system-tunnel troubleshooting profiles menu-bar; do
    test -s "$bundle/docs/$guide.md" || { echo "Missing offline guide: $guide" >&2; exit 1; }
done
