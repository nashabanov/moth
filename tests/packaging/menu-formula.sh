#!/bin/sh
# Use a private copy of Homebrew. No tap registration or changes to installed kegs.
set -eu
cd "$(dirname "$0")/../.."
repo=$(brew --repository)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/brew/bin" "$stage/brew/Library" "$stage/brew/Cellar" "$stage/source"
cp "$repo/bin/brew" "$stage/brew/bin/"
cp -R "$repo/Library/Homebrew" "$stage/brew/Library/"
cp -R LICENSE README.md Cargo.toml Cargo.lock crates src scripts macos "${MOTH_TAP:-../homebrew-tap}/Formula" "$stage/source/"
swiftc -parse-as-library -module-cache-path "$stage/source/target/swift-modules" tests/menu/Package.swift -o "$stage/launch"
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_DEVELOPER=1 HOMEBREW_NO_ANALYTICS=1
export HOMEBREW_NO_INSTALL_FROM_API=1 HOMEBREW_CACHE="$stage/cache" HOMEBREW_LOGS="$stage/logs"
"$stage/brew/bin/brew" ruby -- tests/packaging/menu-formula.rb "$stage" "$PATH" "${MOTH_TEST_XRAY_ZIP:-}"
