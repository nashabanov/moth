#!/bin/bash
# Runs inside the qualified two-job rig after restoring its Ethernet link.
set -euo pipefail
[[ "$GITHUB_ACTIONS" = true && "$RUNNER_OS" = macOS && "$EUID" != 0 ]]
repo=$GITHUB_WORKSPACE
work=$(mktemp -d "$RUNNER_TEMP/packages.XXXXXXXX")
rig=$PWD
cd "$repo"
export HOMEBREW_NO_AUTO_UPDATE=1
# Exercise the stable formula against this candidate before its public tag exists.
git clone -q --no-local "$repo" "$work/source"
candidate=$(git rev-parse HEAD)
test "$(git -C "$work/source" rev-parse HEAD)" = "$candidate"
git clone -q --no-local "$repo" "$work/tap"
python3 - "$work/tap/Formula/moth.rb" "$work/source" "$candidate" <<'PYTHON'
from pathlib import Path
import sys

formula, source, revision = sys.argv[1:]
path = Path(formula)
text = path.read_text()
stable = '  url "https://github.com/nashabanov/moth.git", tag: "v0.1.0"'
assert text.count(stable) == 1
url = f'  url "{Path(source).as_uri()}", using: :git, revision: "{revision}"'
path.write_text(text.replace(stable, url + '\n  version "0.1.0"'))
PYTHON
git -C "$work/tap" -c user.name=fixture -c user.email=fixture@example.invalid commit -qam 'Use local release candidate'
brew tap nashabanov/moth "$work/tap"
brew trust --formula nashabanov/moth/moth nashabanov/moth/moth-xray
scripts/build-macos-tunnel.sh debug
old_cli="$repo/target/debug/moth"
directory=/Library/PrivilegedHelperTools/org.moth.tunnel
plist=/Library/LaunchDaemons/org.moth.tunnel.plist
absent() {
    test ! -e "$directory" && test ! -e "$plist" && ! launchctl print system/org.moth.tunnel >/dev/null 2>&1
}
for channel in homebrew archive cargo; do
    absent
    case "$channel" in
        homebrew)
            brew install nashabanov/moth/moth
            brew test nashabanov/moth/moth-xray
            brew test nashabanov/moth/moth
            engine=$(brew --prefix nashabanov/moth/moth-xray)/bin
            cli=$(brew --prefix nashabanov/moth/moth)/bin/moth ;;
        archive)
            scripts/package-macos.sh "$work/assets"
            sh tests/packaging/macos-archive.sh "$work/assets"
            tar -xzf "$work/assets/moth-0.1.0-macos-arm64.tar.gz" -C "$work"
            cli="$work/moth-0.1.0-macos-arm64/moth"
            engine=$RUNNER_TEMP ;;
        cargo)
            scripts/install-macos-source.sh "$work/cargo"
            cli="$work/cargo/bin/moth"
            engine=$RUNNER_TEMP ;;
    esac
    absent
    echo "$channel: fresh user package installed"
    (cd "$rig" && MOTH_RIG_CLI="$cli" MOTH_RIG_ENGINE_DIR="$engine" python3 ci_full_tunnel.py)
    absent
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
    trap - EXIT
    case "$channel" in
        homebrew) brew uninstall nashabanov/moth/moth nashabanov/moth/moth-xray ;;
        archive) rm -r "$work/moth-0.1.0-macos-arm64" ;;
        cargo) cargo uninstall --root "$work/cargo" moth moth-tunnel-helper ;;
    esac
    test ! -e "$cli"
    echo "$channel: interrupted service upgrade reconciled and removal verified"
done
