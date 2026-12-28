#!/bin/bash
# Called only by the protected promotion job after rebuilding the reviewed OCI layouts.
set -euo pipefail
cd "${1:?expected a reviewed directory}"
[[ "${APPROVED:?missing review digest}" =~ ^[0-9a-f]{64}$ ]]
[[ "$(shasum -a 256 review.json | cut -d' ' -f1)" == "$APPROVED" ]]
registry=docker://ghcr.io/nashabanov/moth

select_package() {
    name=$1
    if [[ $name == approval ]]; then
        name=moth
        ref="homebrew-$(jq -er .version review.json)"
        [[ "$ref" =~ ^homebrew-[0-9]+\.[0-9]+\.[0-9]+$ ]]
        expected=$(jq -er --arg ref "$ref" '.manifests[] |
            select(.annotations["org.opencontainers.image.ref.name"] == $ref) | .digest' moth/index.json)
        expected=${expected#sha256:}
    else
        ref=$(jq -er --arg name "$name" '.packages[$name].ref' review.json)
        [[ "$ref" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9]+)?$ ]]
        expected=$(jq -er --arg name "$name" '.packages[$name].index' review.json)
    fi
    [[ "$expected" =~ ^[0-9a-f]{64}$ ]]
    target="$registry/$name:$ref"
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
for package in moth moth-menu approval; do
    select_package "$package"
    require_absent
done
# A partial upload must leave the tap untouched. Reconcile it before any retry.
# The tap ignores both bottles until the last tag exposes the approved review.
for package in moth moth-menu approval; do
    select_package "$package"
    require_absent
    skopeo copy --all --preserve-digests "oci:$name:$ref" "$target"
    digest=$(skopeo inspect --raw "$target" | shasum -a 256 | cut -d' ' -f1)
    [[ "$digest" == "$expected" ]]
    echo "Verified $target at sha256:$digest"
done
