#!/bin/bash
# Exercise Homebrew's real Git downloader without touching installed taps or kegs.
set -euo pipefail
cd "$(dirname "$0")/../.."
candidate=$(git rev-parse "${1:?pass the candidate revision}^{commit}")
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
repo=$(brew --repository)
mkdir -p "$stage/cache" "$stage/brew/bin" "$stage/brew/Library" "$stage/brew/Cellar"
cp "$repo/bin/brew" "$stage/brew/bin/"
cp -R "$repo/Library/Homebrew" "$stage/brew/Library/"
git clone -q --no-local . "$stage/source"
git -C "$stage/source" branch candidate "$candidate"
git -C "$stage/source" tag -f v0.1.0 "$candidate"
git -C "$stage/source" branch rehearsal "$candidate^"
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_DEVELOPER=1 HOMEBREW_NO_ANALYTICS=1
export HOMEBREW_NO_INSTALL_FROM_API=1 HOMEBREW_CACHE="$stage/cache" HOMEBREW_LOGS="$stage/logs"
"$stage/brew/bin/brew" ruby -- tests/packaging/formula-cache.rb "$stage" "$candidate" "${MOTH_TAP:-../homebrew-tap}"
