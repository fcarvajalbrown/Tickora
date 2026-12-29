#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && { pwd -W 2>/dev/null || pwd; })"
root="$(cd "$here/../.." && { pwd -W 2>/dev/null || pwd; })"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
miner="${MINER_WORK:-$root/work/miner}"
work="${HAND_WORK:-$root/work/hand}"
export BLENDER_USER_CONFIG="$miner/blender_user/config"
export BLENDER_USER_EXTENSIONS="$miner/blender_user/extensions"
export BLENDER_USER_SCRIPTS="$miner/blender_user/scripts"
mkdir -p "$BLENDER_USER_CONFIG" "$BLENDER_USER_EXTENSIONS" "$BLENDER_USER_SCRIPTS" "$work/made"
if [ ! -d "$BLENDER_USER_EXTENSIONS/user_default/mpfb" ]; then
    "$blender" --command extension install-file -r user_default --enable "$miner/cc0/mpfb/add-on-mpfb-v2.0.18.zip"
fi
script="$1"
shift
exec "$blender" -b -t "${HAND_THREADS:-6}" --python-exit-code 1 -P "$here/$script.py" -- \
    --out "$work/made" --textures "${TEXTURES:-C:/Projects/Tickora/work/cc0}" "$@"
