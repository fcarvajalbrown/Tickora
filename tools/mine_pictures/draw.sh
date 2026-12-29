#!/usr/bin/env bash
set -euo pipefail
usage="draw.sh PROGRAMS both|now OUT [WIDTHxHEIGHT]"
programs=${1:?$usage}
set_drawn=${2:?$usage}
out=${3:?$usage}
size=${4:-1920x1080}
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"

while read -r -u 3 who strength name view; do
  [ "$who" = both ] || [ "$set_drawn" = now ] || continue
  [ ! -s "$out/$name.png" ] && [ ! -s "$out/10_$name.png" ] || continue
  if [ "$view" = --hands ]; then
    order=(--hands "$name")
  else
    read -r -a place <<< "$view"
    order=("$name" "${place[@]}")
  fi
  started=$SECONDS
  "$programs/examples/mine_shot" --out "$out" --size "$size" --eye-light "$strength" "${order[@]}"
  test -s "$out/$name.png"
  echo "$name took $((SECONDS - started)) s to draw on this processor"
done 3< <(tr -d '\r' < "$here/views.txt")

if [ ! -s "$out/09_walk_1.png" ]; then
  walk="$out/walk"
  mkdir -p "$walk"
  cp "$here/walk.json" "$walk/walk.json"
  "$programs/tickora-mine-mcp" scenario --record "$walk/walk.json"
  picture=$(find "$walk/pictures" -name '*.png' | head -1)
  cp "$picture" "$out/09_walk_1.png"
  rm -r "$walk"
fi
[ ! -s "$out/hands_pour_15_power.png" ] || mv "$out/hands_pour_15_power.png" "$out/10_hands_pour_15_power.png"
