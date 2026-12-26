#!/bin/sh
# Run from the tagged workspace root on the native release builder.
set -eu
unset MOTH_PACKAGE_XRAY
out=${1:?pass an output directory}
if [ "$(uname -sm)" != "Darwin arm64" ]; then
    echo "The qualified release builder requires Apple silicon and macOS." >&2
    exit 1
fi
scripts/build-macos-tunnel.sh
metadata=$(cargo metadata --no-deps --format-version 1 --locked)
directory=$(printf '%s' "$metadata" | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
version=$(printf '%s' "$metadata" | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "moth"))')
bundle="moth-$version-macos-arm64"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$bundle" "$out"
for binary in moth moth-tunnel-helper; do
    test "$(/usr/bin/lipo -archs "$directory/release/$binary")" = arm64
    install -m 755 "$directory/release/$binary" "$stage/$bundle/"
done
mkdir "$stage/$bundle/docs"
for guide in installation getting-started usage commands terminal-dashboard diagnostics system-tunnel troubleshooting profiles menu-bar; do
    cp "docs/$guide.md" "$stage/$bundle/docs/"
done
cp -R docs/images "$stage/$bundle/docs/"
cp LICENSE CHANGELOG.md "$stage/$bundle/"
# Keep daily use and recovery offline. Point repository-only guides at the release.
sed -e "s|(docs/README.md)|(https://github.com/nashabanov/moth/blob/v$version/docs/README.md)|g" \
    -e "s|(docs/development.md)|(https://github.com/nashabanov/moth/blob/v$version/docs/development.md)|g" \
    -e "s|(docs/roadmap.md)|(https://github.com/nashabanov/moth/blob/v$version/docs/roadmap.md)|g" \
    README.md > "$stage/$bundle/README.md"
COPYFILE_DISABLE=1 tar -czf "$stage/$bundle.tar.gz" -C "$stage" "$bundle"
(cd "$stage" && shasum -a 256 "$bundle.tar.gz" > "$bundle.tar.gz.sha256")
mv "$stage/$bundle.tar.gz" "$stage/$bundle.tar.gz.sha256" "$out/"
