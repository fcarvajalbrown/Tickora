# The player's hand, sleeve and lantern

What the player holds is in the front of every picture. Two outside judges of the mine's corner named it: the second put it at about 30% of the whole gap to Amnesia: The Bunker (`work/night-look/judge2/judgement.md`, difference 1). This page says what it is now, where each part comes from, how to build it and what it costs.

It is a character at steps 3 and 4 of `game-production-steps`: game mesh, textures, and judging in the game's own light. **The pictures are not graded here: the judge does that.**

## What it is

| Part | What it is | Where it comes from |
| --- | --- | --- |
| Hand | The left hand and wrist of the body that `tools/miner` uses: separate fingers closed round the lantern's wire, nails, knuckles | MPFB 2.0.18 with MakeHuman's body (CC0), posed by its own skeleton |
| Skin | One set of pictures of 2048 for all three poses, baked in the rest pose: MakeHuman's skin `middleage_caucasian_male` darkened, creases over every finger joint, tendons, nails with a dark rim, coal in the creases and between the fingers | `tools/hand/arm.py` bakes place, facing, photo, nails and shade; `tools/hand/paint.py` paints |
| Sleeve | A loose sleeve from the wrist to above the elbow: 13 folds in the mesh, each a short slanted run of its own depth that dies out, five close together at the wrist, five inside the elbow, three between, and the outside smooth; 16 fine wrinkles in the relief picture; a cuff with an uneven edge, a seam; pictures of 1024 with a plain weave of 1.5 mm threads, a hem with stitches, sweat stains, coal at the cuff and in the folds | Ours, `sleeve_of` in `arm.py`, `folds.py`, `sleeve` in `paint.py` |
| Lantern | A hurricane lantern with a wire guard, a glass, a burner and a bail of round wire, the same model as the 19 on the rack of the lamp room; six dents, soot on the hood, coal dust on what faces up | Poly Haven `Lantern_01` by Rajil Jose Macatangay (CC0), 2k pictures, `tools/hand/lantern.py` |
| Glass | Drawn as a cut-out: clear where it is clean, dark where it is smoked, at the top, at the foot and in smears. The renderer has no see-through surface yet | `glass` in `paint.py` |
| Shutter | A curved hood of tin with rolled lips, a bead and two dents, sooted; same place, size and movement as before | `shutter` in `lantern.py`, Poly Haven `rusty_metal_02` |
| Flame | A drop of 120 triangles inside the glass | `flame` in `lantern.py` |

The hand that reaches (`hand_reach`) and the hand that holds the can, the prop and the crank (`hand_can`) are the same arm mirrored, with the same pictures, so they belong to one person.

## What the game asks of them, kept

- Metres, x forward, y to the left, z up, as `tools/meshkit` writes them.
- No material of the hand has a name that `look/real.rs` takes for another surface (`_skin`, `_belly`, `_wet`, `_eye`, or a name of its table): the skin is `hand_flesh`. A test in `hands.rs` holds this.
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
| Card time, RTX 3060, 1920x1080, `mine_walk_cost look 1 8 90 --frames 300`, kit 22, two runs each | 6.59 and 6.56 ms | 6.82 and 6.83 ms, with another agent's build running beside it; 6.95 and 7.01 before the sleeve and bulb were mended |
| The same as the tool's sum for a GTX 1080, middle | 13.05 and 13.15 ms | 13.55 and 13.21 ms, of 33.3 |

## Four faults the planner sent back, and their causes

| Fault | Cause | Mending |
| --- | --- | --- |
| In view c the skin shone like polished metal | The material was named `hand_skin`. With real surfaces on, `real_surfaces` in `look/real.rs` gives every material whose name ends in `_skin` the creature's skin: roughness 0.55, shine 0.45, in place of the file's 0.97 and 0.06. Under the hanging lamp, 30 cm away at strength 50, that highlight was about 100 of 255 on top of the colour | The material is `hand_flesh`. The darkening near a lamp (`under_a_lamp`, down to 0.16) is taken out: the arm, lantern and shutter are drawn in their own colour |
| The flame was gone in view c | View c is drawn as `lit`: the generator runs, the player's lamp is out and its shutter shut. The glow in the old picture was the hanging lamp's highlight on the old brass burner, not a flame. The lantern itself is right: shut and out is dark tin; burning and open shows glass, wick and flame and lights fingers and wall; burning and shut hides the flame from behind and shows no light on the lantern | `mine_shot` has a state `open`: generator running, lamp burning, shutter open. View c is drawn with it |
| The sleeve was a stack of even rings | Not the folds. Each ring of the sleeve stood on the centre of the body's points near it, and the body's own edge loops pulled those centres together: in the made mesh the rings tilted 9 to 31 degrees and lay 4.2 to 6.9 mm apart in turn | The rings stand evenly on the smoothed line of the arm's bones, and radius and sideways offset are smoothed 24 times. The folds are new, after two photographs of miners' sleeves by Russell Lee, 1946 (US National Archives 541452 and 540667) |
| The hanging lamp's bulb hid its shade | The glass was a bowl 16 cm across and 14 cm high, glowing 360 times over white at a distance, so bloom covered the dish | In a shaded lamp the glass is 0.4 of its size, 6.6 cm across, hung 12 cm lower so that it shows under the rim, and glows 2 where it was 3 (`SHADED_BULB`, `SHADED_BULB_DROP_CM`, `bulb` in `places.rs`). The spot, its shade line and the haze are as they were |

Ruled out for the skin, each drawn and measured on the back of the hand in view c (178, 157, 128 of 255 before): the order of channels in the surface picture (shade, roughness, metal, as `join_surface_pictures` and the shader read it; metal is 0 on the skin); JPEG on the data picture (roughness 0.97 inside the islands, the empty part is black but lies outside them); the relief picture and its tangents (no change without it); the arm's own light, the housing light and the fill (no change without each); fog, contact shadows and post (no change). Only the hanging lamp's highlight changed it (73, 57, 48 without). A bound on the grazing reflection by the surface's own reflectance, as Unreal has it, changed the sleeve and not the hand, and was taken back.

## What still falls short

Judged by the maker only, beside `steam-0.jpg`, `steam-4.jpg` and `gameplay-demo/252s.jpg`; pictures in `work/night-look/judge4`.

- The fingers are still seen from the back of the fist, as knuckles with dark gaps. The turn of the wrist was not tried.
- In views a, d and h the arm has form but is near black, because it is far from the lamp and only the small arm light reaches it.
- The sleeve's folds are shallow in the mine's soft light: they read in view c and little in a and h. The weave still shimmers in places at 1080p.
- Burning and shut, the lantern shows no slit of light from behind; only its beam ahead and the raised arm tell it from a lantern that is out.
- The shutter is still a curved tin of 15 cm across.
- `hand_can` and `hand_reach` were looked at with the kit at 1920x1080 (`work/night-look/judge4/poses`): they read as hands in sleeves, small and dark.

## Tests and what changed in them

Release, on this computer: `cargo fmt --check` and `cargo clippy --all-targets -D warnings` of tickora-render, tickora-mine and coal-mine are clean. `cargo test` of tickora-mine: 210 in 13 programs, all pass. tickora-render: all pass. coal-mine: all pass after one change, below. `bake_light --check`: the stored light is current. Python: `test_mine_light`, `test_mine_views`, `test_mine_look_plan` and `test_canonical_glb`, 34 pass; `test_mine_assets`, `test_check_mesh` and `test_surface_assets` could not start here, because `soundfile` and `trimesh` are not installed. Not run: the Linux build.

- In `coal-mine/tests/graphics.rs` the colour grade switch is judged at the level of the other subtle switches. At the coarse level it changed 202 pixels before these mendings, of 200 asked, and 194 after. **Mended after the join:** the switch gave the colour back and left the cool shadows of the boarded road on. It turns both off now, the test has a view of that road and asks for the coarse level again. There 97,000 of 230,400 pixels change, 3,500 before. In the other places the grade takes 5% of the colour out, 8 to 108 pixels change, and nobody sees the switch: `main` takes 20% out.

- The arm's budget in `hands.rs` is 6,500 triangles where it was 1,600, and the lantern's is 8,600.
- A frame's limit in `look/mod.rs` is 42,000 triangles where it was 25,000 before this hand (`FRAME_TRIANGLES`): the heaviest frame without the kit has 41,756 with a can carried, 84,088 with the monster in view. The dream's limit in `tests/dream.rs` is 30,000 and a creature where it was 25,000 and a creature: its heaviest view has 79,413 and failed the old one.
- With kit 22 the six judged views have 77,830 to 159,238 triangles (a 131,164, c 122,498, d 121,566, e 77,830, g 114,832, h 159,238). No test limits a frame with the kit.
- Stored pictures that change and were not recorded again: every one that shows the player's arm, lantern or other hand, and every one with a shaded hanging lamp's bulb.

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
| The arm near a hanging lamp | drawn in its full colour; darkened by nearness to the lamp | its full colour, now that the skin is matt | `under_a_lamp` of commit 3ad9a71a |
| How the skin escapes the creature's surface | another name for the material; `real_surfaces` leaves alone a material that has its own file, which also changes `chalk`, `nail`, `rust` and `brick_red_wet` of the kit | another name, `hand_flesh`: nothing else changes | rename it back and change `real_surfaces` |
| The lantern in view c | out and shut, as the judges saw it before (`c_wall_shut.png`); burning and open | burning and open: it shows glass, flame and light on the fingers | draw c with `lit` |
| The bulb of a shaded lamp | 16 cm as it was; 6.6 cm under the rim | 6.6 cm, glow 2 | `SHADED_BULB` 1, `SHADED_BULB_DROP_CM` 0, `bulb` 3 |
| How the colour grade switch is tested | at the coarse level with fewer pixels asked; at the subtle level; at the coarse level with a view of the boarded road | the coarse level, with that view | `views` in `tests/graphics.rs` |
| The hand on the fuel can, found after the join | turn the arm about the handle; another pose of the mesh | nothing yet: the forearm goes down through the can, seen in the pictures `monster`, `hide-hangs` and `walk-1` | `gripping_the_handle` in `hands.rs` |
| A frame's triangle limit without the kit | 25,000 as it was, with a hand of 2,400; close above what a frame has with this hand | 42,000, above 41,756 | `FRAME_TRIANGLES` in `look/mod.rs` and fewer triangles in `tools/hand` |

## Next step

Turn the wrist of `hand_lamp` in `tools/hand/holds.py` so that the fingers show round the wire as in `gameplay-demo/252s.jpg`, then deepen the sleeve's folds at the elbow (`FOLDS` in `tools/hand/folds.py`) and draw views a, c and h again.

## Credits

`assets/gen/hand/CREDITS.md`.
