#!/usr/bin/env bash
set -euo pipefail
target="${1:?usage: linux-goldens-copy.sh <windows checkout as /mnt/c/...>}"
cd "$HOME/tickora-check"
{ git diff --name-only -- scenarios/goldens; git ls-files --others --exclude-standard -- scenarios/goldens; } | while read -r golden; do
  mkdir -p "$(dirname "$target/$golden")"
  cp "$golden" "$target/$golden"
  echo "copied $golden"
done
git checkout -q -- scenarios
git clean -qfd -- scenarios/goldens
