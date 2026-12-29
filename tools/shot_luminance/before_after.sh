#!/usr/bin/env bash
set -euo pipefail
drawn="${1:?name the folder that holds before and after}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
python="${PYTHON:-python}"
measure="$root/tools/shot_luminance/shot_luminance.py"
in_a_sheet=8
cd "$drawn"
pairs=()
for picture in after/*.png; do
    pairs+=("before/${picture#after/}" "$picture")
done
mkdir -p sheets
for ((first = 0; first < ${#pairs[@]}; first += in_a_sheet)); do
    part=$((first / in_a_sheet + 1))
    "$python" "$measure" sheet --out "sheets/colour-$part.jpg" --columns 2 "${pairs[@]:first:in_a_sheet}"
    "$python" "$measure" sheet --grey --out "sheets/grey-$part.jpg" --columns 2 "${pairs[@]:first:in_a_sheet}"
done
"$python" "$measure" stats "${pairs[@]}" | tee luminance.txt
