#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W)"
root="$(cd "$here/../.." && pwd -W)"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
work="${MINER_WORK:-$root/work/miner}"
export MINER_PYTHON="${MINER_PYTHON:-C:/Projects/Tickora/.venv/Scripts/python.exe}"
export BLENDER_USER_CONFIG="$work/blender_user/config"
export BLENDER_USER_EXTENSIONS="$work/blender_user/extensions"
export BLENDER_USER_SCRIPTS="$work/blender_user/scripts"
mkdir -p "$BLENDER_USER_CONFIG" "$BLENDER_USER_EXTENSIONS" "$BLENDER_USER_SCRIPTS"
if [ ! -d "$BLENDER_USER_EXTENSIONS/user_default/mpfb" ]; then
    "$blender" --command extension install-file -r user_default --enable "$work/cc0/mpfb/add-on-mpfb-v2.0.18.zip"
fi
exec "$blender" -b -t 6 --python-exit-code 1 -P "$here/miner.py" -- \
    --out "$work/made" --work "$work" --textures "${TEXTURES:-C:/Projects/Tickora/work/cc0}" "$@"
