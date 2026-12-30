#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && { pwd -W 2>/dev/null || pwd; })"
root="$(cd "$here/../.." && { pwd -W 2>/dev/null || pwd; })"
blender="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.0/blender.exe}"
sources="${SOURCES:-$root/work/near/sources}"
made="${NEAR_WORK:-$root/work/near}/made"
out="$root/assets/gen/near"
jerrycan="$sources/metal_jerrycan"
threads="${NEAR_THREADS:-4}"
mkdir -p "$made" "$out/meshes"
"$blender" -b -t "$threads" --python-exit-code 1 -P "$here/can.py" -- --out "$made" --model "$jerrycan/metal_jerrycan.gltf"
"$blender" -b -t "$threads" --python-exit-code 1 -P "$here/build.py" -- --out "$made" --old "$root/assets/gen/mine/meshes"
python "$here/paint_can.py" "$made" "$out" --model "$jerrycan"
python "$here/sheets.py" "$out" --textures "${TEXTURES:-$sources}" --rust "${RUST:-$sources}"
cp "$made"/near_*.glb "$out/meshes/"
python "$here/shade.py" "$out"
python "$here/belongings.py" "$out/meshes"
if [ -n "${SKIN:-}" ]; then
    bake=(--no-bake)
    if [ -f "$SKIN" ]; then
        bake=()
    fi
    HAND_WORK="${NEAR_WORK:-$root/work/near}" bash "$here/../hand/build.sh" arm hand_lamp hand_can hand_carry hand_reach "${bake[@]}" --skin "$SKIN"
    python "$here/../hand/regrip.py" --meshes "$made" --out "$made" --frames "$made/sleeve_frames.json"
    python "$here/../hand/resleeve.py" --meshes "$made" --out "$made" --frames "$made/sleeve_frames.json"
    cp "$made/sleeve_frames.json" "$here/../hand/sleeve_frames.json"
    if [ -d "$root/work/small" ]; then cp "$made/sleeve_frames.json" "$root/work/small/"; fi
    cp "$made"/hand_{lamp,can,carry,reach}.glb "$root/assets/gen/hand/meshes/"
    TRIES="${TRIES-$(python -c "import sys; sys.path.insert(0, sys.argv[1]); import holds; print(*holds.TRIES)" "$here/../hand")}"
    if [ -n "$TRIES" ] && [ -d "$root/work/small" ]; then
        HAND_WORK="${NEAR_WORK:-$root/work/near}" bash "$here/../hand/build.sh" arm $TRIES --no-bake --skin "$SKIN"
        python "$here/../hand/resleeve.py" --meshes "$made" --out "$made" --frames "$made/sleeve_frames.json"
        for try in $TRIES; do cp "$made/$try.glb" "$root/work/small/"; done
        cp "$made/sleeve_frames.json" "$root/work/small/tries_sleeve_frames.json"
    fi
    HAND_WORK="${NEAR_WORK:-$root/work/near}" bash "$here/../hand/build.sh" lantern
    cp "$made/hand_lamp_shutter.glb" "$root/assets/gen/hand/meshes/"
    python "$here/../hand/paint.py" "$made" "$root/assets/gen/hand" --only tin --textures "${RUST:-$sources}"
    if [ -f "$SKIN" ]; then
        python "$here/../hand/paint.py" "$made" "$root/assets/gen/hand" --only skin
        python "$here/../hand/paint.py" "$made" "$root/assets/gen/hand" --only sleeve
    fi
fi
