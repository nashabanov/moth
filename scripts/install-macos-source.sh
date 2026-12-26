#!/bin/sh
# Install a matched pair from the current checkout into a fresh Cargo root.
set -eu
unset MOTH_PACKAGE_XRAY
prefix=${1:?pass a new Cargo installation root}
if [ -e "$prefix" ] || [ -L "$prefix" ]; then
    echo "Choose a new installation root for this build." >&2
    exit 1
fi
parent=$(cd "$(dirname "$prefix")" && pwd)
prefix="$parent/$(basename "$prefix")"
stage=$(mktemp -d "$parent/.moth-source.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cargo install --locked --root "$stage" --path crates/moth-tunnel-helper
digest=$(/usr/bin/shasum -a 256 < "$stage/bin/moth-tunnel-helper")
MOTH_PACKAGE_HELPER_SHA256=${digest%% *} cargo install --locked --root "$stage" --path .
# Rename the staged directory itself. A concurrent completed install is nonempty.
python3 -c 'import os,sys; os.rename(sys.argv[1], sys.argv[2])' "$stage" "$prefix"
