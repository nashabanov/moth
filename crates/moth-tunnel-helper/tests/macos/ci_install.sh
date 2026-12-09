#!/bin/sh
# Disposable GitHub macOS runner only.
set -eu
[ "${RUNNER_OS:-}" = macOS ] && [ "${GITHUB_ACTIONS:-}" = true ]
first="$RUNNER_TEMP/first-package"
mkdir "$first"
cp "$GITHUB_WORKSPACE/target/debug/moth" "$GITHUB_WORKSPACE/target/debug/moth-tunnel-helper" "$first/"
cli="$first/moth"
helper="$first/moth-tunnel-helper"
directory=/Library/PrivilegedHelperTools/org.moth.tunnel
plist=/Library/LaunchDaemons/org.moth.tunnel.plist
[ ! -e "$directory" ] && [ ! -e "$plist" ]
/usr/bin/sw_vers
/usr/bin/uname -m
/usr/bin/id -u
/bin/ls -lde /Library /Library/PrivilegedHelperTools /Library/LaunchDaemons || :
trap 'sudo -n /bin/ls -lde "$directory" "$directory/"* "$plist" 2>/dev/null || :; "$cli" tunnel uninstall' EXIT
"$cli" tunnel setup
"$cli" tunnel setup
"$helper" inspect-installation-v1
/bin/launchctl print system/org.moth.tunnel >/dev/null
test "$(/usr/bin/stat -f '%u:%OLp' "$plist")" = 0:644
test "$(/usr/bin/stat -f '%u:%OLp' "$directory/helper-a")" = 0:755
/usr/bin/cmp "$helper" "$directory/helper-a"
python3 crates/moth-tunnel-helper/tests/macos/ci_commit.py
python3 crates/moth-tunnel-helper/tests/macos/ci_lifecycle.py "$cli" "$RUNNER_TEMP/xray"
# Re-sign the unchanged test image ad hoc to obtain a distinct package digest.
# First prove that the original CLI rejects this substitution before upgrading.
pkg="$RUNNER_TEMP/second-package"
/bin/mkdir "$pkg"
/bin/cp "$helper" "$pkg/moth-tunnel-helper"
/bin/cp "$cli" "$pkg/moth"
/usr/bin/codesign --force --sign - --identifier org.moth.ci.upgrade "$pkg/moth-tunnel-helper"
if "$pkg/moth" tunnel setup >"$RUNNER_TEMP/moth-substitute.log" 2>&1; then exit 1; fi
grep -F 'package digest' "$RUNNER_TEMP/moth-substitute.log"
/usr/bin/cmp "$helper" "$directory/helper-a"
digest=$(/usr/bin/shasum -a 256 < "$pkg/moth-tunnel-helper")
MOTH_PACKAGE_HELPER_SHA256=${digest%% *} cargo build --locked -p moth
/bin/cp "$GITHUB_WORKSPACE/target/debug/moth" "$pkg/moth"
cli="$pkg/moth"
"$cli" tunnel setup
/usr/bin/cmp "$pkg/moth-tunnel-helper" "$directory/helper-b"
"$pkg/moth-tunnel-helper" inspect-installation-v1
"$cli" tunnel uninstall
"$cli" tunnel uninstall
test ! -e "$directory"
test ! -e "$plist"
if /bin/launchctl print system/org.moth.tunnel >/dev/null 2>&1; then exit 1; fi
# After uninstall, inspection must fail before creating a user daemon.
empty=$(/usr/bin/mktemp -d /private/tmp/moth-absent.XXXXXXXX)
export MOTH_RUNTIME_DIR="$empty/run"
if "$cli" tunnel down >"$RUNNER_TEMP/moth-down.log" 2>&1; then exit 1; fi
grep -F 'moth tunnel setup' "$RUNNER_TEMP/moth-down.log"
test ! -e "$MOTH_RUNTIME_DIR"
rmdir "$empty"
trap - EXIT
