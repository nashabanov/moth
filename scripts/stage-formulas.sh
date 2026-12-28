#!/bin/bash
# Stage both clients in a disposable Actions tap without changing the source checkout.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${GITHUB_SHA:-}" =~ ^[0-9a-f]{40}$ ]]
tap=$(brew --repository nashabanov/tap)
[[ "$(cd "$tap" && pwd -P)" != "$(pwd -P)" ]]
remote=$(git -C "$tap" remote get-url origin)
test "${remote%.git}" = https://github.com/nashabanov/homebrew-tap
test -z "$(git -C "$tap" status --porcelain -- Formula)"
pin=$(dirname "$0")/macos-xray.json
engine_version=$(jq -er .version "$pin")
grep -Fxq "  url \"https://github.com/XTLS/Xray-core/releases/download/v$engine_version/Xray-macos-arm64-v8a.zip\"" "$tap/Formula/moth-xray.rb"
grep -Fxq "  sha256 \"$(jq -er .sha256 "$pin")\"" "$tap/Formula/moth-xray.rb"
version=${1:?expected Cargo version}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
for name in moth moth-menu; do
    file="$tap/Formula/$name.rb"
    # Source qualification must build the candidate even when its version is already bottled.
    # Remove the trailing separator too. Homebrew adds it back during bottle --merge.
    sed -E -e '/^  bottle do$/,/^$/d' \
        -e "s/revision: \"[0-9a-f]{40}\"/revision: \"$GITHUB_SHA\"/" \
        -e "s/^  version .*/  version \"$version\"/" "$file" > "$file.staged"
    mv "$file.staged" "$file"
    grep -Fq "revision: \"$GITHUB_SHA\"" "$file"
    grep -Fxq "  version \"$version\"" "$file"
    grep -Fxq '  depends_on "nashabanov/tap/moth-xray"' "$file"
done
