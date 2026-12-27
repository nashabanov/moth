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
git clone -q --no-local "$repo" "$work/tap"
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
brew tap nashabanov/moth "$work/tap"
# Stage the actual checkout even while the public tap still points to the prior release.
candidate=$(git -C "$repo" rev-parse HEAD)
version=$(cargo metadata --locked --format-version 1 --no-deps | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="moth"))')
bash scripts/stage-formulas.sh "$version"
brew trust --formula nashabanov/moth/moth-menu nashabanov/moth/moth nashabanov/moth/moth-xray
scripts/build-macos-tunnel.sh debug
old_cli="$repo/target/debug/moth"
test "$("$old_cli" --version)" = "moth $version"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
directory=/Library/PrivilegedHelperTools/org.moth.tunnel
plist=/Library/LaunchDaemons/org.moth.tunnel.plist
absent() {
    test ! -e "$directory" && test ! -e "$plist" && ! launchctl print system/org.moth.tunnel >/dev/null 2>&1
}
menu=nashabanov/moth/moth-menu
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
    (cd "$rig" && MOTH_RIG_CLI="$cli" MOTH_RIG_ENGINE_DIR="$engine" python3 ci_full_tunnel.py)
    absent
}

for channel in homebrew archive cargo; do
    absent
    case "$channel" in
        homebrew)
            brew install nashabanov/moth/moth
            verify_source nashabanov/moth/moth cold
            brew test nashabanov/moth/moth-xray
            brew test nashabanov/moth/moth
            engine=$(brew --prefix nashabanov/moth/moth-xray)/bin
            cli=$(brew --prefix nashabanov/moth/moth)/bin/moth ;;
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
    qualify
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
            brew reinstall nashabanov/moth/moth-xray
            brew test nashabanov/moth/moth-xray
            seed_stale_tag nashabanov/moth/moth
            brew reinstall nashabanov/moth/moth
            verify_source nashabanov/moth/moth stale
            brew test nashabanov/moth/moth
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
    qualify
    echo "$channel: proxy and tunnel after reinstall verified"
    case "$channel" in
        homebrew)
            brew uninstall nashabanov/moth/moth
            menu_only
            brew uninstall "$menu"
            test ! -e "$prefix/opt/moth-menu"
            test ! -L "$prefix/opt/moth-menu"
            # Homebrew may autoremove the dependency with the last client.
            if test -e "$engine/xray"; then
                brew uninstall nashabanov/moth/moth-xray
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
if grep -Fqx "  version \"$version\"" Formula/moth.rb && grep -Fqx '  bottle do' Formula/moth.rb; then
    tap=$(brew --repository nashabanov/moth)
    cp Formula/moth.rb Formula/moth-menu.rb "$tap/Formula/"
    brew trust --formula nashabanov/moth/moth "$menu" nashabanov/moth/moth-xray
    brew install nashabanov/moth/moth "$menu"
    bash tests/packaging/check-pour.sh "$version" --builder
    "$work/launch" "$app"
    brew reinstall nashabanov/moth/moth "$menu"
    bash tests/packaging/check-pour.sh "$version" --builder
    brew uninstall "$menu"
    brew test nashabanov/moth/moth
    brew test nashabanov/moth/moth-xray
    brew uninstall nashabanov/moth/moth
    if test -e "$prefix/opt/moth-xray"; then
        brew uninstall nashabanov/moth/moth-xray
    fi
    for name in moth moth-menu moth-xray; do
        test ! -e "$prefix/Cellar/$name" && test ! -L "$prefix/opt/$name" || exit 1
    done
    absent
    echo "Published bottles: default pour, launch, reinstall and removal verified"
fi
