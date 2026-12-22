#!/usr/bin/env bash
set -euo pipefail
step="$1"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
references="${REFERENCE_FRAMES:?set REFERENCE_FRAMES to the folder of reference frames}"
python="${PYTHON:-python}"
out="$root/target/audit/$step"
"$root/target/release/examples/mine_shot.exe" --out "$out" > /dev/null
demo="$references/gameplay-demo"
"$python" "$root/tools/shot_luminance/shot_luminance.py" sheet --out "$out-vs-ref.png" --columns 2 \
    "$out/start_lamp.png" "$demo/276s.jpg" \
    "$out/monster_12m.png" "$demo/576s.jpg" \
    "$out/lamp_near.png" "$references/steam-0.jpg" \
    "$out/tunnel_power.png" "$demo/252s.jpg" \
    "$out/wall_2m.png" "$demo/396s.jpg" \
    "$out/tunnel_dark.png" "$demo/360s.jpg"
