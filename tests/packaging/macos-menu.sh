#!/bin/sh
# Exercise the exact bundle that a user extracts, independently of the build tree.
set -eu
zip=${1:?pass the Moth ZIP}
mode=${2:---standard}
case "$mode" in
    --local|--standard|--release) ;;
    *) echo 'Expected --local, --standard or --release.' >&2; exit 2 ;;
esac
if [ "$mode" != --local ]; then
    # Compare against this archive only. Never follow paths supplied by the checksum file.
    digest=$(shasum -a 256 < "$zip")
    if ! printf '%s  %s\n' "${digest%% *}" "$(basename "$zip")" | cmp -s - "$zip.sha256"; then
        echo 'Checksum mismatch or missing SHA-256 file' >&2
        exit 1
    fi
fi
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ditto -x -k "$zip" "$stage"
app="$stage/Moth.app"
bin="$app/Contents/MacOS"
plist="$app/Contents/Info.plist"
cmp LICENSE "$app/Contents/Resources/LICENSE"
test "$(plutil -extract CFBundleVersion raw "$plist")" = 2
test "$(plutil -extract LSUIElement raw "$plist")" = true
test "$(plutil -extract CFBundleExecutable raw "$plist")" = MothMenu
test -x "$bin/MothMenu"
test -x "$bin/moth"
codesign --verify --deep --strict "$app"
if [ "$mode" = --release ]; then
    codesign --verify --strict -R='anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists' "$app"
    xcrun stapler validate "$app"
    spctl --assess --type execute "$app"
fi
version=$(plutil -extract CFBundleShortVersionString raw "$plist")
if [ "$mode" = --standard ]; then
    test "$(basename "$zip")" = "Moth-$version-macos-$(uname -m).zip"
    for binary in moth MothMenu; do
        test "$(/usr/bin/lipo -archs "$bin/$binary")" = "$(uname -m)"
        codesign -dv "$bin/$binary" 2>&1 | grep -q '^Signature=adhoc$'
    done
fi
test "$("$bin/moth" --version)" = "moth $version"
if [ -n "${MOTH_TEST_LAUNCHER:-}" ]; then
    "$MOTH_TEST_LAUNCHER" "$app"
fi
if [ -n "${MOTH_TEST_NATIVE:-}" ]; then
    python3 tests/menu/workflow.py "$bin/moth" "$MOTH_TEST_NATIVE"
fi
