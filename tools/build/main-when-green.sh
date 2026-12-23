#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
sha="$(git rev-parse "${1:?usage: main-when-green.sh <revision>}")"
run=""
for _ in $(seq 60); do
  run="$(gh run list --commit "$sha" --workflow ci --limit 1 --json databaseId --jq '.[0].databaseId // empty')"
  [ -n "$run" ] && break
  sleep 5
done
[ -n "$run" ] || { echo "no CI run for $sha"; exit 2; }
echo "run $run for $sha"
until [ "$(gh run view "$run" --json status --jq .status)" = completed ]; do sleep 60; done
gh run view "$run" --json jobs --jq '.jobs[] | .name + " " + .conclusion, (.steps[] | select(.conclusion=="failure") | "  FAILED: " + .name)'
[ "$(gh run view "$run" --json conclusion --jq .conclusion)" = success ] || { echo "RED: main not moved"; exit 1; }
git push origin "$sha:refs/heads/main" 2>&1 | tail -1
