#!/usr/bin/env bash
out=C:/Projects/Tickora/work/hand/$1; mkdir -p $out
export TICKORA_MINE_KIT=C:/Projects/Tickora/work/kit-made-22
shot=C:/Projects/Tickora/target/hand/release/examples/mine_shot.exe
only=${2:-ach}
draw() { case $only in *${1:0:1}*) $shot --out $out --size ${SIZE:-1920x1080} "$@" 2>&1 | grep -iE "error|panic|hand|warn" ;; esac; }
draw a_east 1.0 8.0 90 -4 lit
draw c_wall 1.0 8.9 60 -8 lit
draw e_lampout 1.0 8.0 90 -4 lamp
draw h_enter 1.1 7.55 72 -20 lit
draw g_glow 1.0 8.9 60 -8 glow
