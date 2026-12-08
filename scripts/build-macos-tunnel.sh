#!/bin/sh
# Build the user CLI against the exact helper image this package will ship.
set -eu
profile=${1:-release}
case "$profile" in
    release) set -- --release ;;
    debug) set -- ;;
    *) exit 2 ;;
esac
cargo build --locked "$@" -p moth-tunnel-helper
directory=$(cargo metadata --no-deps --format-version 1 --locked | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
digest=$(/usr/bin/shasum -a 256 < "$directory/$profile/moth-tunnel-helper")
MOTH_PACKAGE_HELPER_SHA256=${digest%% *} cargo build --locked "$@" -p moth
