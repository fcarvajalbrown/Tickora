#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && { pwd -W 2>/dev/null || pwd; })"
root="$(cd "$here/../.." && { pwd -W 2>/dev/null || pwd; })"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
export CREATURE_PYTHON="${CREATURE_PYTHON:-C:/Projects/Tickora/.venv/Scripts/python.exe}"
name="$1"
shift
work="${CREATURE_WORK:-$root/work/creatures}/$name"
exec "$blender" -b --factory-startup --python-exit-code 1 -P "$here/build.py" -- "$name" \
    --out "$work/made" --work "$work" \
    --textures "${TEXTURES:-C:/Projects/Tickora/work/cc0}" "$@"
