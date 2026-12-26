#!/bin/bash
# Called only by the protected promotion job after rebuilding the reviewed OCI layouts.
set -euo pipefail
cd "${1:?expected a reviewed directory}"
[[ "${APPROVED:?missing review digest}" =~ ^[0-9a-f]{64}$ ]]
[[ "$(shasum -a 256 review.json | cut -d' ' -f1)" == "$APPROVED" ]]
registry=docker://ghcr.io/nashabanov/moth

select_package() {
    ref=$(jq -er --arg name "$1" '.packages[$name].ref' review.json)
    [[ "$ref" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9]+)?$ ]]
    target="$registry/$1:$ref"
}
require_absent() {
    if error=$(skopeo inspect --raw "$target" 2>&1); then
        echo "Refusing to overwrite $target" >&2
        exit 1
    fi
    if ! grep -Eiq '(manifest|name) unknown' <<<"$error"; then
        echo "Cannot confirm absence of $target" >&2
        exit 1
    fi
}
for name in moth moth-menu; do
    select_package "$name"
    require_absent
done
# A partial upload must leave the tap untouched. Reconcile it before any retry.
for name in moth moth-menu; do
    select_package "$name"
    require_absent
    skopeo copy --all --preserve-digests "oci:$name:$ref" "$target"
    digest=$(skopeo inspect --raw "$target" | shasum -a 256 | cut -d' ' -f1)
    [[ "$digest" == "$(jq -er --arg name "$name" '.packages[$name].index' review.json)" ]]
    echo "Verified $target at sha256:$digest"
done
