#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -W)"
root="$(cd "$here/../.." && pwd -W)"
usage="build.sh body|head|skin [PERSON...] makes the people of tools/people/people into work/people/made"
step="${1:?$usage}"
shift
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
python="${PEOPLE_PYTHON:-C:/Projects/Tickora/.venv/Scripts/python.exe}"
work="$root/work/people"
textures="${TEXTURES:-C:/Projects/Tickora/work/cc0}"
export BLENDER_USER_CONFIG="$root/work/miner/blender_user/config"
export BLENDER_USER_EXTENSIONS="$root/work/miner/blender_user/extensions"
export BLENDER_USER_SCRIPTS="$root/work/miner/blender_user/scripts"
export PYTHONDONTWRITEBYTECODE=1
data="$BLENDER_USER_EXTENSIONS/user_default/mpfb/data"
export PEOPLE_BASE="$data/3dobjs/base.obj"
people=()
for name in "${@:-boy worn old_woman heavy}"; do
    for one in $name; do people+=("$here/people/$one.person.json"); done
done
if [ "$step" = skin ]; then
    exec "$python" "$here/skin.py" "${people[@]}" --out "$work/made" --work "$work" --packs "$work/packs" --base-data "$data" --textures "$textures" --size "${PEOPLE_SIZE:-2048}"
fi
exec "$blender" -b -t 6 --python-exit-code 1 -P "$here/people.py" -- "$step" "${people[@]}" \
    --out "$work/made" --work "$work" --packs "$work/packs" --textures "$textures"
