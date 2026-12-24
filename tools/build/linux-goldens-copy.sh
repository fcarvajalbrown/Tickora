#!/usr/bin/env bash
set -euo pipefail
target="${1:?usage: linux-goldens-copy.sh <windows checkout as /mnt/c/...>}"
cd "$HOME/tickora-check"
git diff --name-only -- scenarios/goldens | while read -r golden; do
  cp "$golden" "$target/$golden"
  echo "copied $golden"
done
git checkout -q -- scenarios
