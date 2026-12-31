#!/bin/bash
# Runs inside the qualified two-job rig after restoring its Ethernet link.
set -euo pipefail
[[ "$GITHUB_ACTIONS" = true && "$RUNNER_OS" = macOS && "$EUID" != 0 ]]
repo=$GITHUB_WORKSPACE
work=$(mktemp -d "$RUNNER_TEMP/packages.XXXXXXXX")
rig=$PWD
cd "$repo"
export HOMEBREW_NO_AUTO_UPDATE=1
# Exercise the exact public source revision with a private copy of this tap.
export HOMEBREW_NO_INSTALL_CLEANUP=1
verify_source() {
    local cache
    cache=$(brew --cache --build-from-source "$1")
    test "$(git -C "$cache" rev-parse HEAD)" = "$candidate"
    echo "$1: verified $candidate after $2 install"
}
seed_stale_tag() {
    local cache
    cache=$(brew --cache --build-from-source "$1")
    test "$(git -C "$cache" rev-parse HEAD)" = "$candidate"
    test "$cache" = "$(brew --cache)/${1##*/}--git"
    git -C "$cache" checkout --quiet --detach "$candidate^"
    git -C "$cache" tag -f v0.1.0 HEAD
}
brew tap nashabanov/tap
tap=$(brew --repository nashabanov/tap)
# Stage the actual checkout even while the public tap still points to the prior release.
candidate=$(git -C "$repo" rev-parse HEAD)
version=$(cargo metadata --locked --format-version 1 --no-deps | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="moth"))')
bash scripts/stage-formulas.sh "$version"
brew trust --formula nashabanov/tap/moth-menu nashabanov/tap/moth nashabanov/tap/moth-xray
scripts/build-macos-tunnel.sh debug
old_cli="$repo/target/debug/moth"
test "$("$old_cli" --version)" = "moth $version"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
directory=/Library/PrivilegedHelperTools/org.moth.tunnel
plist=/Library/LaunchDaemons/org.moth.tunnel.plist
absent() {
    test ! -e "$directory" && test ! -e "$plist" && ! launchctl print system/org.moth.tunnel >/dev/null 2>&1
}
menu=nashabanov/tap/moth-menu
prefix=$(brew --prefix)
app="$prefix/opt/moth-menu/libexec/Moth.app"
swiftc -parse-as-library tests/menu/Package.swift -o "$work/launch"
menu_only() {
    test ! -e "$prefix/bin/moth" && test ! -L "$prefix/bin/moth" || return 1
    brew test "$menu"
    "$work/launch" "$app"
    absent
}
brew install "$menu"
verify_source "$menu" cold
menu_only
seed_stale_tag "$menu"
brew reinstall "$menu"
verify_source "$menu" stale
menu_only
echo "Menu-only installation, launch and reinstall verified"

qualify() {
    absent
    (cd "$rig" && MOTH_RIG_CLI="$cli" MOTH_RIG_ENGINE_DIR="$engine" \
        MOTH_RIG_CHANNEL="$channel" MOTH_RIG_INSTALL="$1" python3 ci_full_tunnel.py)
    absent
}

for channel in homebrew archive cargo; do
    absent
    case "$channel" in
        homebrew)
            brew install nashabanov/tap/moth
            verify_source nashabanov/tap/moth cold
            brew test nashabanov/tap/moth-xray
            brew test nashabanov/tap/moth
            engine=$(brew --prefix nashabanov/tap/moth-xray)/bin
            cli=$(brew --prefix nashabanov/tap/moth)/bin/moth ;;
        archive)
            scripts/package-macos.sh "$work/assets"
            sh tests/packaging/macos-archive.sh "$work/assets"
            tar -xzf "$work/assets/moth-${version}-macos-arm64.tar.gz" -C "$work"
            cli="$work/moth-${version}-macos-arm64/moth"
            engine=$RUNNER_TEMP ;;
        cargo)
            scripts/install-macos-source.sh "$work/cargo"
            cli="$work/cargo/bin/moth"
            engine=$RUNNER_TEMP ;;
    esac
    absent
    echo "$channel: fresh user package installed"
    qualify fresh
    # Keep both candidate images for independent inspection across retries.
    # A reported partial activation or release may require an explicit retry.
    manage() {
        local binary=$1 verb=$2 image result
        if "$binary" tunnel "$verb" >"$work/management.log" 2>&1; then
            return
        else
            result=$?
        fi
        cat "$work/management.log"
        test "$result" = 1
        grep -Fq 'Cannot verify the helper outcome' "$work/management.log"
        if test -f "$plist"; then
            image=$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$plist")
            case "$image" in
                "$directory/helper-a"|"$directory/helper-b") ;;
                *) return 1 ;;
            esac
            cmp -s "$image" "${old_cli%/*}/moth-tunnel-helper" ||
                cmp "$image" "${cli%/*}/moth-tunnel-helper"
        fi
        echo "$channel: retrying $verb after inspecting the partial installation"
        "$binary" tunnel "$verb"
    }
    installed_matches() {
        local image
        image=$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$plist")
        cmp "${1%/*}/moth-tunnel-helper" "$image"
        "${1%/*}/moth-tunnel-helper" inspect-installation-v1
    }
    "$old_cli" tunnel setup
    trap '"$cli" tunnel uninstall' EXIT
    manage "$cli" setup
    installed_matches "$cli"
    manage "$old_cli" setup
    installed_matches "$old_cli"
    # Stop at the durable rollback record and launchd unload, then recover.
    sudo -n install -m 600 -o root -g wheel "$plist" "$directory/previous"
    sudo -n launchctl bootout system/org.moth.tunnel
    manage "$cli" setup
    test ! -e "$directory/previous"
    installed_matches "$cli"
    manage "$cli" uninstall
    absent
    manage "$cli" uninstall
    absent
    trap - EXIT
    case "$channel" in
        homebrew)
            brew reinstall nashabanov/tap/moth-xray
            brew test nashabanov/tap/moth-xray
            seed_stale_tag nashabanov/tap/moth
            brew reinstall nashabanov/tap/moth
            verify_source nashabanov/tap/moth stale
            brew test nashabanov/tap/moth
            "$work/launch" "$app" ;;
        archive)
            rm -r "$work/moth-${version}-macos-arm64"
            tar -xzf "$work/assets/moth-${version}-macos-arm64.tar.gz" -C "$work" ;;
        cargo)
            if scripts/install-macos-source.sh "$work/cargo"; then exit 1; fi
            cargo uninstall --root "$work/cargo" moth moth-tunnel-helper
            scripts/install-macos-source.sh "$work/reinstall"
            cli="$work/reinstall/bin/moth" ;;
    esac
    qualify reinstall
    echo "$channel: proxy and tunnel after reinstall verified"
    case "$channel" in
        homebrew)
            brew uninstall nashabanov/tap/moth
            menu_only
            brew uninstall "$menu"
            test ! -e "$prefix/opt/moth-menu"
            test ! -L "$prefix/opt/moth-menu"
            # Homebrew may autoremove the dependency with the last client.
            if test -e "$engine/xray"; then
                brew uninstall nashabanov/tap/moth-xray
            fi
            test ! -e "$prefix/opt/moth-xray"
            test ! -L "$prefix/opt/moth-xray"
            test ! -e "$prefix/Cellar/moth-xray" ;;
        archive) rm -r "$work/moth-${version}-macos-arm64" ;;
        cargo) cargo uninstall --root "$work/reinstall" moth moth-tunnel-helper ;;
    esac
    test ! -e "$cli"
    echo "$channel: interrupted service upgrade reconciled and removal verified"
done

# Restore the shipped formulas after the independent source-cache trials.
# The builder has Rust. Require a real default pour even if compilation could succeed.
git -C "$tap" restore -- Formula/moth.rb Formula/moth-menu.rb
if grep -Fqx "  version \"$version\"" "$tap/Formula/moth.rb" && grep -Fqx '  bottle do' "$tap/Formula/moth.rb"; then
    brew trust --formula nashabanov/tap/moth "$menu" nashabanov/tap/moth-xray
    brew install nashabanov/tap/moth "$menu"
    bash tests/packaging/check-pour.sh "$version" --builder
    "$work/launch" "$app"
    brew reinstall nashabanov/tap/moth "$menu"
    bash tests/packaging/check-pour.sh "$version" --builder
    brew uninstall "$menu"
    brew test nashabanov/tap/moth
    brew test nashabanov/tap/moth-xray
    brew uninstall nashabanov/tap/moth
    if test -e "$prefix/opt/moth-xray"; then
        brew uninstall nashabanov/tap/moth-xray
    fi
    for name in moth moth-menu moth-xray; do
        test ! -e "$prefix/Cellar/$name" && test ! -L "$prefix/opt/$name" || exit 1
    done
    absent
    echo "Published bottles: default pour, launch, reinstall and removal verified"
fi
brew untap nashabanov/tap
