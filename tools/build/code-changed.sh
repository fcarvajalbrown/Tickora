#!/usr/bin/env bash
set -uo pipefail
base="${1:?usage: code-changed.sh <branch or commit to compare with>}"

answer() {
  echo "$2" >&2
  echo "code=$1"
  exit 0
}

passed_runs() {
  gh api "repos/$GITHUB_REPOSITORY/actions/workflows/ci.yml/runs?head_sha=$1&event=push&status=success&per_page=1" --jq .total_count
}

has_passed() {
  local count
  count="$(passed_runs "$1")"
  [ "${count:-0}" -gt 0 ] 2>/dev/null
}

here="$(git rev-parse HEAD)"
! has_passed "$here" || answer false "$here has passed already, on another branch"
depth=()
[ -z "${GITHUB_ACTIONS:-}" ] || depth=(--depth=1)
git fetch -q --no-tags "${depth[@]}" origin "$base" || answer true "cannot fetch $base: every job runs"
sha="$(git rev-parse FETCH_HEAD)"
has_passed "$sha" || answer true "$sha has no passed run: every job runs"
changed="$(git diff --name-only --no-renames "$sha" HEAD)" || answer true "cannot compare with $sha: every job runs"
while IFS= read -r path; do
  case "$path" in
    "" | docs/*.md | notes/*.md | CHANGELOG.md | CLAUDE.md | PRD.md | README.md | ROADMAP.md) ;;
    *) answer true "$path is not text: every job runs" ;;
  esac
done <<< "$changed"
answer false "only text differs from $sha, which passed"
