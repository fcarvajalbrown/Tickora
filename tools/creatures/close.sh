#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && { pwd -W 2>/dev/null || pwd; })"
root="$(cd "$here/../.." && { pwd -W 2>/dev/null || pwd; })"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
export CREATURE_PYTHON="${CREATURE_PYTHON:-C:/Projects/Tickora/.venv/Scripts/python.exe}"
name="$1"
work="${CREATURE_WORK:-$root/work/creatures}/$name"
<<<<<<< HEAD
exec "$blender" -b --factory-startup --python-exit-code 1 -P "$here/close.py" -- "$name" \
    --blend "$work/$name.blend" --out "$work"
=======
today="$root/assets/gen/creatures"
draw() { "$blender" -b --factory-startup --python-exit-code 1 -P "$here/close.py" -- "$name" --out "$work" "$@"; }
draw --model "$work/made/$name.glb" --pictures "$work/made"
draw --model "$work/made/$name.glb" --pictures "$work/made" --views pair --mark _new
draw --model "$today/$name.glb" --pictures "$today" --views pair --mark _before
>>>>>>> origin/overnight/mine-next
