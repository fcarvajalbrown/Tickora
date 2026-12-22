#!/usr/bin/env bash
set -euo pipefail
common="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --path-format=absolute --git-common-dir)"
main="$(cd "$(dirname "$common")" && pwd)"
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
export PATH="$main/work/toolchain/bin:$PATH"
export WINDRES="$(cygpath -m "$main/work/toolchain/w64devkit/bin/windres.exe")"
export AR="$(cygpath -m "$main/work/toolchain/w64devkit/bin/ar.exe")"
export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_TEST_DEBUG=0
exec "$@"
