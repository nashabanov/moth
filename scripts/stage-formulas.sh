#!/bin/bash
# Stage both clients in a disposable Actions tap without changing the source checkout.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${GITHUB_SHA:-}" =~ ^[0-9a-f]{40}$ ]]
tap=$(brew --repository nashabanov/moth)
[[ "$(cd "$tap" && pwd -P)" != "$(pwd -P)" ]]
test "$(git -C "$tap" rev-parse HEAD)" = "$GITHUB_SHA"
version=${1:?expected Cargo version}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
for name in moth moth-menu; do
    file="$tap/Formula/$name.rb"
    # Source qualification must build the candidate even when its version is already bottled.
    sed -E -e '/^  bottle do$/,/^  end$/d' \
        -e "s/revision: \"[0-9a-f]{40}\"/revision: \"$GITHUB_SHA\"/" \
        -e "s/^  version .*/  version \"$version\"/" "$file" > "$file.staged"
    mv "$file.staged" "$file"
    grep -Fq "revision: \"$GITHUB_SHA\"" "$file"
    grep -Fxq "  version \"$version\"" "$file"
done
