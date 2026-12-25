#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W)"
root="$(cd "$here/../.." && pwd -W)"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
name="$1"
exec "$blender" -b --factory-startup --python-exit-code 1 -P "$here/animate.py" -- "$name" \
    --blend "$root/work/creatures/$name/$name.blend" --out "$root/assets/gen/creatures"
