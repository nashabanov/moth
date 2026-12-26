#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mode=${1:---local}
case "$mode" in
    --local|--app-only) ;;
    --dist) dist=${2:?pass a distribution directory} ;;
    *) echo 'Usage: build-macos-menu.sh [--local | --app-only | --dist DIRECTORY]' >&2; exit 2 ;;
esac
if [ "$mode" != --app-only ]; then unset MOTH_PACKAGE_XRAY; fi
cargo build --locked --release -p moth
metadata=$(cargo metadata --no-deps --format-version 1 --locked)
out=$(printf '%s' "$metadata" | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
version=$(printf '%s' "$metadata" | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "moth"))')
arch=$(uname -m)
stage=$(mktemp -d "$out/menu.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/Moth.app"
bin="$app/Contents/MacOS"
mkdir -p "$bin" "$app/Contents/Resources"
cp LICENSE "$app/Contents/Resources/"
cp macos/MenuBar/Info.plist "$app/Contents/"
if [ -n "${MOTH_PACKAGE_XRAY:-}" ]; then
    plutil -insert MothXrayDirectory -string "$(dirname "$MOTH_PACKAGE_XRAY")" "$app/Contents/Info.plist"
fi
plutil -insert CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
install -m 755 "$out/release/moth" "$bin/moth"
swiftc -O -module-cache-path "$out/swift-modules" macos/MenuBar/*.swift -o "$bin/MothMenu"
for binary in moth MothMenu; do
    test "$(/usr/bin/lipo -archs "$bin/$binary")" = "$arch"
done
codesign --force --sign - "$bin/moth"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
if [ "$mode" = --dist ]; then
    zip="Moth-$version-macos-$arch.zip"
    ditto -c -k --keepParent "$app" "$stage/$zip"
    (cd "$stage" && shasum -a 256 "$zip" > "$zip.sha256")
    mkdir -p "$dist"
    mv "$stage/$zip" "$stage/$zip.sha256" "$dist/"
    printf '%s\n' "$dist/$zip"
    exit 0
fi
if [ "$mode" = --local ]; then
    ditto -c -k --keepParent "$app" "$out/Moth-$arch-local.zip"
fi
if [ -e "$out/Moth.app" ]; then
    mv "$out/Moth.app" "$stage/previous.app"
fi
mv "$app" "$out/Moth.app"
printf '%s\n' "$out/Moth.app"
