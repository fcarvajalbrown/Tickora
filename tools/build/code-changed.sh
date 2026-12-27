#!/usr/bin/env bash
set -uo pipefail
base="${1:?usage: code-changed.sh <branch or commit to compare with>}"

answer() {
  echo "$2" >&2
  echo "code=$1"
  exit 0
}

git fetch -q --no-tags --depth=1 origin "$base" || answer true "cannot fetch $base: every job runs"
sha="$(git rev-parse FETCH_HEAD)"
passed="$(gh api "repos/$GITHUB_REPOSITORY/actions/workflows/ci.yml/runs?head_sha=$sha&event=push&status=success&per_page=1" --jq .total_count)"
[ "${passed:-0}" -gt 0 ] 2>/dev/null || answer true "$sha has no passed run: every job runs"
changed="$(git diff --name-only --no-renames "$sha" HEAD)" || answer true "cannot compare with $sha: every job runs"
while IFS= read -r path; do
  case "$path" in
    "" | docs/*.md | notes/*.md | CHANGELOG.md | CLAUDE.md | PRD.md | README.md | ROADMAP.md) ;;
    *) answer true "$path is not text: every job runs" ;;
  esac
done <<< "$changed"
answer false "only text differs from $sha, which passed"
