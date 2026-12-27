# The player's hand, sleeve and lantern

What the player holds is in the front of every picture. Two outside judges of the mine's corner named it: the second put it at about 30% of the whole gap to Amnesia: The Bunker (`work/night-look/judge2/judgement.md`, difference 1). This page says what it is now, where each part comes from, how to build it and what it costs.

It is a character at steps 3 and 4 of `game-production-steps`: game mesh, textures, and judging in the game's own light. **The pictures are not graded here: the judge does that.**

## What it is

| Part | What it is | Where it comes from |
| --- | --- | --- |
| Hand | The left hand and wrist of the body that `tools/miner` uses: separate fingers closed round the lantern's wire, nails, knuckles | MPFB 2.0.18 with MakeHuman's body (CC0), posed by its own skeleton |
| Skin | One set of pictures of 2048 for all three poses, baked in the rest pose: MakeHuman's skin `middleage_caucasian_male` darkened, creases over every finger joint, tendons, nails with a dark rim, coal in the creases and between the fingers | `tools/hand/arm.py` bakes place, facing, photo, nails and shade; `tools/hand/paint.py` paints |
| Sleeve | A loose sleeve from the wrist to above the elbow: 13 folds in the mesh, a cuff with an uneven edge, a seam; pictures of 1024 with a plain weave of 1.5 mm threads, a hem with stitches, sweat stains, coal at the cuff and in the folds | Ours, `sleeve_of` in `arm.py`, `folds.py`, `sleeve` in `paint.py` |
| Lantern | A hurricane lantern with a wire guard, a glass, a burner and a bail of round wire, the same model as the 19 on the rack of the lamp room; six dents, soot on the hood, coal dust on what faces up | Poly Haven `Lantern_01` by Rajil Jose Macatangay (CC0), 2k pictures, `tools/hand/lantern.py` |
| Glass | Drawn as a cut-out: clear where it is clean, dark where it is smoked, at the top, at the foot and in smears. The renderer has no see-through surface yet | `glass` in `paint.py` |
| Shutter | A curved hood of tin with rolled lips, a bead and two dents, sooted; same place, size and movement as before | `shutter` in `lantern.py`, Poly Haven `rusty_metal_02` |
| Flame | A drop of 120 triangles inside the glass | `flame` in `lantern.py` |

The hand that reaches (`hand_reach`) and the hand that holds the can, the prop and the crank (`hand_can`) are the same arm mirrored, with the same pictures, so they belong to one person.

## What the game asks of them, kept

- Metres, x forward, y to the left, z up, as `tools/meshkit` writes them.
- `hand_lamp`: the bail's top wire lies along y through (0.25, 0, 0.155); the forearm leaves towards (-0.01, 0.19, -0.02). The lantern stands on (0.25, 0, -0.125) and is 28 cm high, so its scale is 0.95 of Poly Haven's.
- The flame stays 1 cm below `FLAME_LOCAL`, inside the glass; `FLAME_LOCAL`, `BEAM_LOCAL` and the glow are unchanged.
- The shutter is the arc of 80 to 280 degrees at 7.55 cm, from 6.5 to 17.1 cm, and slides 9 cm.
- `hand_can`: a fist round a bar along z through the origin, the index finger towards +z. `hand_reach`: the wrist on the origin, the fingers along x.
- The material of the sleeve is one primitive of its own, because the arm at the crank is made from it.
- No rule of play and no hash changes.

## How to build it

1. `bash tools/hand/build.sh arm --skin <MakeHuman skin>.png` makes the three arms and bakes the skin (about a minute). It needs the MPFB extension that `tools/miner` installs; `MINER_WORK` names that folder.
2. `bash tools/hand/build.sh lantern --model <Lantern_01.gltf> --size 2048` makes lantern, shutter and flame.
3. `python tools/hand/paint.py work/hand/made assets/gen/hand` paints every picture, writes the five material files and copies the meshes.

Poses are in `tools/hand/holds.py`: the bend of each finger joint, the thumb, and where grip and forearm must point. The files are in `assets/gen/hand`, laid out as a kit (`materials`, `meshes`, `normals`, `textures`), each material in its own text file (ADR 0016) with colour, surface and relief pictures (ADR 0011). `hands.rs` embeds the folder.

## What it costs

| | Before | Now |
| --- | --- | --- |
| Triangles, arm with lantern, shutter and flame | 2,410 | TRIANGLES_NOW |
| Triangles, the other arm when it shows | 1,734 | 6,324 |
| Pictures | 128 pixels | skin and lantern 2048, sleeve 1024, shutter and glass 512 |
| Made files in git | 0.66 MB | SIZE_NOW MB more |
| Frame time, RTX 3060, 1920x1080 | FRAME_BEFORE | FRAME_NOW |

## What still falls short

SHORT_LIST

## Open choices

Each was taken as the recommended option and is still Felipe's to make.

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| Which lantern | the hurricane lantern of the rack; a miner's safety lamp of gauze and brass, which no free model was found for | the hurricane lantern: it is the one the player takes from the rack, and it is made by a modeller | `--model` of `lantern.py` |
| Bare hand or glove | bare, as in The Bunker's store picture 4; a glove, as in its picture 0 | bare: the miner of `docs/design/miner.md` wears none | a new skin and nails off in `paint.py` |
| Sleeve down or turned up | down to the wrist; turned up to the elbow as `miner.md` builds his shirt | down: the judges asked for cloth, a cuff and a wrist that turns into the sleeve | `CUFF_AT` in `folds.py` |
| Size of the pictures | 2048 for skin and lantern; 1024 for all | 2048: 2.6 MB more in git than 1024 | `--size` |
| The old hand files in `assets/gen/mine` | leave them; take them out with their specs, the manifest and the tests | left, unused by the game, so that `tools/meshkit` and its tests stay as they are | delete `hand_*` from `specs/mine` and build the kit again |
| The glass | a cut-out with smoke; no glass until the renderer can draw see-through surfaces | the cut-out | `hand_glass` in `lantern.py` |

## Credits

`assets/gen/hand/CREDITS.md`.
