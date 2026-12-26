#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
logs="$here/../../work/people/logs"
usage="all.sh STEPS [PERSON...] runs steps such as body,head,skin in turn, waiting for any other Blender, and stops when a game starts"
steps="${1:?$usage}"
shift
mkdir -p "$logs"
playing() { tasklist | grep -qiE "HITMAN3|AmnesiaTheBunker"; }
for step in ${steps//,/ }; do
    for person in "${@:-boy worn old_woman heavy}"; do
        for one in $person; do
            playing && { echo "a game is running, stopped before $step $one"; exit 1; }
            if [ "$step" != skin ]; then while tasklist | grep -qi "blender.exe"; do sleep 5; done; fi
            bash "$here/build.sh" "$step" "$one" > "$logs/$step-$one.log" 2>&1 || { tail -15 "$logs/$step-$one.log"; exit 1; }
            grep -E "body \{|_calm \{|_afraid \{|moustache on|^[a-z_]+_calm$" "$logs/$step-$one.log" || true
        done
    done
done
