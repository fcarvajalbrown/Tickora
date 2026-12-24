#!/usr/bin/env bash
set -uo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
distro="${TICKORA_WSL:-kali-linux}"
if [ -z "${WSL_DISTRO_NAME:-}" ]; then
  asked="${1:?usage: linux-check.sh <revision> <cargo arguments>...}"
  shift
  revision="$(git -C "$repo" rev-parse --verify "$asked^{commit}")" || exit 1
  echo "linux-check: $asked is $revision in $repo"
  repo="$(cd "$(dirname "$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir)")" && pwd)"
  windows_script="$(cygpath -m "$repo/tools/build/linux-check.sh")"
  drive="$(printf %s "${windows_script:0:1}" | tr A-Z a-z)"
  MSYS_NO_PATHCONV=1 exec wsl -d "$distro" -- bash "/mnt/$drive${windows_script:2}" "$revision" "$@"
fi
revision="${1:?usage: linux-check.sh <revision> <cargo arguments>...}"
shift
tools="$HOME/tickora-tools"
tree="$HOME/tickora-check"
[ -d "$tree/.git" ] || git -c safe.directory='*' clone -q "$repo" "$tree"
git -C "$tree" -c safe.directory='*' fetch -q --force "$repo" "$revision"
git -C "$tree" checkout -q --detach FETCH_HEAD
mkdir -p "$tools/bin"
printf '#!/bin/sh\nexec "%s/zig/zig" cc "$@"\n' "$tools" > "$tools/bin/zigcc"
chmod +x "$tools/bin/zigcc"
export PATH="$tools/rust/bin:$PATH"
export CARGO_HOME="$tools/cargo-home" CARGO_NET_OFFLINE=true
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$tools/bin/zigcc"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export TICKORA_ADAPTER=software
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-$(ls /usr/share/vulkan/icd.d/lvp_icd*.json | head -1)}"
cd "$tree" && exec cargo "$@"
