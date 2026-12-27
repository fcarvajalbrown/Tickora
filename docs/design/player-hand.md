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
- The arm, lantern and shutter are drawn darker near a lit hanging lamp: from their full colour at 2.6 m down to 0.16 of it (`LAMP_BURNS_WITHIN_CM`, `LEAST_UNDER_A_LAMP`).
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
| Triangles, arm with lantern, shutter and flame | 2,410 | 14,892 (skin 3,396, sleeve 2,928, lantern 5,900, glass 420, shutter 2,128, flame 120) |
| Triangles, the other arm when it shows | 1,734 | 6,324 |
| Pictures | 128 pixels | skin and lantern 2048, sleeve 1024, shutter and glass 512 |
| Made files in git | 0.66 MB | 5.2 MB more |
| Card time, RTX 3060, 1920x1080, `mine_walk_cost look 1 8 90 --frames 300`, kit 22, two runs each | 6.59 and 6.56 ms | 6.95 and 7.01 ms |
| The same as the tool's sum for a GTX 1080, middle | 13.05 and 13.15 ms | 13.72 and 13.81 ms, of 33.3 |

## What still falls short

Judged by the maker only, beside `steam-0.jpg`, `steam-4.jpg` and `gameplay-demo/252s.jpg`; sheet `work/night-look/hand.jpg`.

- **View c does not hold.** Standing under the hanging lamp, the back of the hand still shines pale and grey, brighter than the rail behind it. The colour picture is dark (0.034 linear), the surface is matt (0.97) and its shine is 0.06, and the arm, lantern and shutter are darkened down to 0.16 of their colour within 2.6 m of a lit hanging lamp (`under_a_lamp` in `hands.rs`), which took the sleeve and the shutter down but not the sheen. The cause was not found: it is a highlight and not colour, because the tint did not change it. To look at next: the highlight of a light 40 cm away at a grazing angle in the renderer, and the relief picture of the skin.
- The fingers are seen from the back of the fist, so they read as knuckles with dark gaps, not as four fingers as in `252s.jpg`. The contract of the grip (wire along y, forearm from the lower left) fixes that view.
- The shutter is still a curved tin of 15 cm across round the lantern, because its place, size and slide are the game's. From behind it hides the glass and the flame while the lantern is shut, so the flame through the glass is seen only with the shutter open.
- The weave of the sleeve shimmers in places at 1080p. Nails and creases are there but small in every view the game has.
- In views a and h the arm is dark and has form, but is close to black on the side away from the lamp.
- `hand_reach` and `hand_can` were looked at only in the small pictures of `mine_shot --hands`, without the kit.

## Tests and what changed in them

`cargo test --release -p tickora-mine --lib`: 99 of 99. `cargo fmt --check -p tickora-mine`: clean. Not run: clippy, the other crates, the Linux build, `tests/tools/test_mine_assets.py`, and the stored pictures.

- The arm's budget in `hands.rs` is 6,500 triangles where it was 1,600, and the lantern's is 8,600.
- A frame's limit in `look/mod.rs` is 45,000 triangles where it was 25,000 (`FRAME_TRIANGLES`): the heaviest frame without the kit has 42,356 with a can carried.
- Stored pictures that change and were not recorded again: every one that shows the player's arm, lantern or other hand, so those of `mine_shot` and of the mine's play pictures with the lantern held.

## Next step

Find why the skin shines in view c (`bash work/hand/draw.sh <name> c` with `work/kit-made-22`), then look at `hand_can` and `hand_reach` at full size with the kit.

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
| The arm near a hanging lamp | drawn in its full colour; darkened by nearness to the lamp; the lamp's light kept off the arm in the renderer | darkened by nearness, down to 0.16 | `LEAST_UNDER_A_LAMP` to 1 |
| A frame's triangle limit without the kit | 25,000 as it was, with a hand of 2,400; 45,000 with this hand | 45,000 | `FRAME_TRIANGLES` in `look/mod.rs` and fewer triangles in `tools/hand` |

## Credits

`assets/gen/hand/CREDITS.md`.
