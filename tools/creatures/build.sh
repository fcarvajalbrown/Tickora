#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W)"
root="$(cd "$here/../.." && pwd -W)"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
export CREATURE_PYTHON="${CREATURE_PYTHON:-C:/Projects/Tickora/.venv/Scripts/python.exe}"
name="$1"
shift
exec "$blender" -b --factory-startup --python-exit-code 1 -P "$here/build.py" -- "$name" \
    --out "$root/assets/gen/creatures" --work "$root/work/creatures/$name" \
    --textures "${TEXTURES:-C:/Projects/Tickora/work/cc0}" "$@"
