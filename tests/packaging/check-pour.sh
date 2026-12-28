#!/bin/bash
# Inspect an installed pair. Hosted build machines may already have Rust.
set -euo pipefail
version=${1:?expected version}
case "${2:-}" in
    --builder) ;;
    --clean)
        for tool in rustc cargo rustup; do
            if command -v "$tool" >/dev/null; then
                echo "Expected a clean shell without $tool" >&2
                exit 1
            fi
        done
        test ! -d "$HOME/.rustup"
        test ! -d "$(brew --cellar)/rust"
        ;;
    *) echo "Use --builder or --clean" >&2; exit 1 ;;
esac
test "$(uname -m)" = arm64
test "$(brew --prefix)" = /opt/homebrew
for name in moth moth-menu; do
    formula=nashabanov/tap/$name
    prefix=$(brew --prefix "$formula")
    jq -e '.poured_from_bottle == true and .source.tap == "nashabanov/tap" and
           [.runtime_dependencies[].full_name] == ["nashabanov/tap/moth-xray"]' \
        "$prefix/INSTALL_RECEIPT.json" >/dev/null
    brew test "$formula"
    if [[ $name == moth ]]; then
        bin="$prefix/bin"
        digest=$(shasum -a 256 < "$bin/moth-tunnel-helper")
        LC_ALL=C grep -aFq "${digest%% *}" "$bin/moth"
    else
        app="$prefix/libexec/Moth.app"
        codesign --verify --deep --strict "$app"
        test "$(plutil -extract MothXrayDirectory raw "$app/Contents/Info.plist")" = /opt/homebrew/opt/moth-xray/bin
        bin="$app/Contents/MacOS"
    fi
    test "$("$bin/moth" --version)" = "moth $version"
    test "$(lipo -archs "$bin/moth")" = arm64
    PATH="$(brew --prefix nashabanov/tap/moth-xray)/bin:$PATH" MOTH_TEST_KEG_ONLY=1 \
        python3 -B tests/fixtures/release_recovery.py "$bin/moth"
done
