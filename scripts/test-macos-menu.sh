#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then
    app=$(scripts/build-macos-menu.sh)
    out=$(dirname "$app")
    zip="$out/Moth-$(uname -m)-local.zip"
    mode=--local
elif [ "$#" -eq 1 ]; then
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    zip=$1
    mode=--standard
else
    echo "Usage: test-macos-menu.sh [DISTRIBUTION_ZIP]" >&2
    exit 2
fi
swiftc -module-cache-path "$out/swift-modules" macos/MenuBar/Bridge.swift macos/MenuBar/Companion.swift macos/MenuBar/Presentation.swift macos/MenuBar/Terminal.swift tests/menu/main.swift -o "$out/menu-test"
swiftc -parse-as-library -module-cache-path "$out/swift-modules" tests/menu/Package.swift -o "$out/menu-package-test"
MOTH_TEST_NATIVE="$out/menu-test" MOTH_TEST_LAUNCHER="$out/menu-package-test" tests/packaging/macos-menu.sh "$zip" "$mode"
