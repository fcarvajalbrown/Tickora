#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W)"
root="$(cd "$here/../.." && pwd -W)"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
name="$1"
work="${CREATURE_WORK:-$root/work/creatures}/$name"
exec "$blender" -b --factory-startup --python-exit-code 1 -P "$here/animate.py" -- "$name" \
    --blend "$work/$name.blend" --out "$work/made"
