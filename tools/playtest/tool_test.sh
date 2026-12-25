set -eu
bot=$1
folder=$2
threads=${3:-6}
each=all,no-pickaxe,without-pickaxe,no-props,without-props,no-lumps,without-lumps
alone=without-props+without-lumps,without-pickaxe+without-lumps,without-pickaxe+without-props
none=without-pickaxe+without-props+without-lumps
play() {
    "$bot" playtest "$folder" --threads "$threads" --bots "$1" --tools "$2" --seeds "$3" > /dev/null
    echo "$1 $2 $3 done"
}
round() {
    play try-pickaxe,try-props,try-lumps all "200000..$2"
    play human "$each" "200000..$1"
    play human "$alone,$none" "200000..$3"
    play careful "$each" "200000..$3"
    play digger all,no-pickaxe,without-pickaxe "200000..$3"
    play timberman all,no-props,without-props "200000..$3"
    play thrower all,no-lumps,without-lumps "200000..$3"
    play hurried "$each" "200000..$3"
    play dawdler "all,$none" "200000..$4"
}
round 201000 200300 200400 200200
round 201000 200600 201500 200500
round 205000 201000 203000 201000
round 210000 201000 210000 202000
