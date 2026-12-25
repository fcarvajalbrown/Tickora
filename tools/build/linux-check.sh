#!/usr/bin/env bash
set -uo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
distro="${TICKORA_WSL:-kali-linux}"
if [ -z "${WSL_DISTRO_NAME:-}" ]; then
  in_wsl() {
    local path drive
    path="$(cygpath -am "$1")"
    drive="$(printf %s "${path:0:1}" | tr A-Z a-z)"
    printf %s "/mnt/$drive${path:2}"
  }
  asked="${1:?usage: linux-check.sh <revision> <cargo arguments>...}"
  shift
  revision="$(git -C "$repo" rev-parse --verify "$asked^{commit}")" || exit 1
  echo "linux-check: $asked is $revision in $repo"
  main="$(dirname "$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir)")"
  MSYS_NO_PATHCONV=1 exec wsl -d "$distro" -- env "TICKORA_LINUX_TREE=${TICKORA_LINUX_TREE:-tickora-check}" bash "$(in_wsl "$repo")/tools/build/linux-check.sh" --from "$(in_wsl "$main")" "$revision" "$@"
fi
if [ "${1:-}" = --from ]; then
  repo="$2"
  shift 2
fi
revision="${1:?usage: linux-check.sh <revision> <cargo arguments>...}"
shift
tools="$HOME/tickora-tools"
tree="$HOME/${TICKORA_LINUX_TREE:-tickora-check}"
[ -d "$tree/.git" ] || git -c safe.directory='*' clone -q "$repo" "$tree"
git -C "$tree" -c safe.directory='*' fetch -q --force "$repo" "$revision" || exit 1
git -C "$tree" checkout -q --detach "$revision" || exit 1
revision="$(git -C "$tree" rev-parse HEAD)"
git -C "$tree" log -1 --format='checking %h %s'
mkdir -p "$tools/bin"
printf '#!/bin/sh\nexec "%s/zig/zig" cc "$@"\n' "$tools" > "$tools/bin/zigcc"
chmod +x "$tools/bin/zigcc"
export PATH="$tools/rust/bin:$PATH"
export CARGO_HOME="$tools/cargo-home" CARGO_NET_OFFLINE=true
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$tools/bin/zigcc"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export TICKORA_ADAPTER=software
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-$(ls /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)}"
cd "$tree" || exit 1
cargo "$@"
result=$?
now="$(git rev-parse HEAD)"
if [ "$now" != "$revision" ]; then
  echo "linux-check: $tree was switched to $now during the run, so this result counts for nothing"
  exit 1
fi
exit $result
