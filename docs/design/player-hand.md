# The player's hand, sleeve and lantern

What the player holds is in the front of every picture. Two outside judges of the mine's corner named it: the second put it at about 30% of the whole gap to Amnesia: The Bunker (`work/night-look/judge2/judgement.md`, difference 1). This page says what it is now, where each part comes from, how to build it and what it costs.

It is a character at steps 3 and 4 of `game-production-steps`: game mesh, textures, and judging in the game's own light. **The pictures are not graded here: the judge does that.**

## What it is

| Part | What it is | Where it comes from |
| --- | --- | --- |
| Hand | The left hand and wrist of the body that `tools/miner` uses: separate fingers closed round the lantern's wire, nails, knuckles | MPFB 2.0.18 with MakeHuman's body (CC0), posed by its own skeleton |
| Skin | One set of pictures of 2048 for all three poses, baked in the rest pose: MakeHuman's skin `middleage_caucasian_male` darkened, creases over every finger joint, tendons, nails with a dark rim, coal in the creases and between the fingers | `tools/hand/arm.py` bakes place, facing, photo, nails and shade; `tools/hand/paint.py` paints |
| Sleeve | A loose sleeve from the wrist to above the elbow: 13 folds in the mesh, each a short slanted run of its own depth that dies out, five close together at the wrist, five inside the elbow, three between, and the outside smooth; 16 fine wrinkles in the relief picture; a cuff with an uneven edge, a seam; pictures of 2048 with a plain weave of 0.72 mm threads, a hem with stitches, sweat stains, coal at the cuff and in the folds | Ours, `sleeve_of` in `arm.py`, `folds.py`, `sleeve` in `paint.py` |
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
- `hand_can`: a hand closed round a bar about 4 cm thick along z through the origin, the index finger towards +z. `hand_reach`: the wrist on the origin, the fingers along x.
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

## Every state with a hand on the screen

The hand was judged in one state, the lantern held while standing. `mine_shot --hands` drives the rules to every other one and draws it with fixed ticks; names after it pick the pictures. The game has no crouching, no climbing and no hiding by the player: "hide" is the second creature. Turning moves the arms with the eye, so a fast turn looks as a slow one.

| State | Names | What was wrong | Now |
| --- | --- | --- | --- |
| Lantern shut, half, open, out, run down, wound, raised, lowered; walking, sideways, running; up, down, at a wall | `hands_on`, `hands_off`, `hands_raising`, `hands_lantern_` | The upper end of the sleeve was an open pipe in the lower left corner, black inside, seen best with the lantern open | Every sleeve goes on until it is out of the picture, and is closed (`leading_out_of_view`) |
| Fuel can, with all of the above | `hands_can_` | The forearm went down through the can; the fist was shut round nothing, with the handle's three rods through the fingers | The hand lies over the handle, the thumb and fingers go under it, the forearm comes from the right (`gripping_the_handle`, `straightened`) |
| Taking a can, the lantern or a timber | `hands_take_`, `hands_rack_`, `hands_prop_comes_` | It stood in the hand from one tick to the next | It comes up from below the picture in the half second of the reach |
| Pouring | `hands_pour_` | The can was gone in the first tick and an empty hand reached out | The can is tipped with its spout down, then goes down out of the picture |
| Setting a timber, letting one fall to run | `hands_prop_goes_`, `hands_prop_falls_` | The timber and the hand were gone in one tick | The empty hand draws back from where the timber was; a dropped timber falls out of the picture |
| A timber in the hand | `hands_timber_` | The timber cut through the fingers, whose ends lay loose on its far side | The fingers go round it |
| Crank of the cage and of the gate | `hands_crank_`, `hands_can_crank_`, `hands_dream_crank_` | The upper arm was an open pipe in nearly every picture, and the elbow two pipes that did not meet | Both halves are straight, meet in a round elbow and are closed (`crank_arm`). A can set down is not drawn while the hand is on the crank |
| Lever, switch, bell | `hands_switch_`, `hands_dream_bell_` | Nothing beyond the sleeve | As it was. The hand reaches ahead and is not led to the lever: open row |
| Caught, crushed | `--catch`, `--crush` | A timber would have ended above the lower edge | It falls further |
| The dream | `hands_dream_` | The same lantern and hands, the same faults | The same mendings |

`--view-width` draws the widest view the settings allow (80 degrees, which is also the usual one). Windows of 9:16, 1:1, 4:3, 21:9 and 32:9 were drawn with a can, a timber, the crank, the bell and pouring. The widest was drawn at 2048x576. In a square window the upper arm at the crank is a dark lump at the lower edge.

What was done is kept beside the rules and not in them: `Mine::last_deed` is not hashed, not saved and read only by `hands.rs`.

`hand_can` was made again with `bash tools/hand/build.sh arm hand_can --no-bake --skin <picture>`; the pictures of the skin are as they were. Tests in `hands.rs`: a sleeve is open only at its cuff, no part of the arm is inside the can and the hand is on all sides of its handle, a can comes from below and is poured before it goes.

Each arm has 24 triangles more. The heaviest frame without the kit has about 42,970 with a can, 42,918 before, of the 43,000 the test in `look/mod.rs` allows: the next piece must take some out. The time of a frame was not measured again. `tickora-assets/tests/games.rs` allows a sleeve those 24 triangles beyond its file, and shows the reaching hand by stopping the generator, since pouring shows the can now. Views a and h are the same to the last pixel; in c only the lower left corner changes, where the open end of the sleeve was.

### The surface buildings and the dark cut wood

Drawn before and after with the lantern shut and open (`work/hands-all/surf`). `cutwood` is only the sleepers of the tubs' track in the yard and the sawn ends of the stacked logs; walls, posts, tubs, doors and roofs are other wood and did not change by one pixel. The ends still read as sawn wood, darker than before and matt, as rule 5 of `mine-standard.md` asks. Right as they are; nothing was changed.

## What still falls short

Judged by the maker only, beside `steam-0.jpg`, `steam-4.jpg` and `gameplay-demo/252s.jpg`; pictures in `work/night-look/judge4`.

- The fingers are still seen from the back of the fist, as knuckles with dark gaps. The turn of the wrist was not tried.
- In views a, d and h the arm has form but is near black, because it is far from the lamp and only the small arm light reaches it.
- The sleeve's folds are shallow in the mine's soft light: they read in view c and little in a and h. The weave still shimmers in places at 1080p.
- Burning and shut, the lantern shows no slit of light from behind; only its beam ahead and the raised arm tell it from a lantern that is out.
- The shutter is still a curved tin of 15 cm across.
- The iron cross on the can's side and its corners shine near the lantern; that is the can's own mesh.
- Pouring shows no fuel, and the spout is not led to the filler.

## Tests and what changed in them

Release, on this computer: `cargo fmt --check` and `cargo clippy --all-targets -D warnings` of tickora-render, tickora-mine and coal-mine are clean. `cargo test` of tickora-mine: 210 in 13 programs, all pass. tickora-render: all pass. coal-mine: all pass after one change, below. `bake_light --check`: the stored light is current. Python: `test_mine_light`, `test_mine_views`, `test_mine_look_plan` and `test_canonical_glb`, 34 pass; `test_mine_assets`, `test_check_mesh` and `test_surface_assets` could not start here, because `soundfile` and `trimesh` are not installed. Not run: the Linux build.

- In `coal-mine/tests/graphics.rs` the colour grade switch is judged at the level of the other subtle switches. At the coarse level it changed 202 pixels before these mendings, of 200 asked, and 194 after. **Mended after the join:** the switch gave the colour back and left the cool shadows of the boarded road on. It turns both off now, the test has a view of that road and asks for the coarse level again. There 97,000 of 230,400 pixels change, 3,500 before. In the other places the grade takes 5% of the colour out, 8 to 108 pixels change, and nobody sees the switch: `main` takes 20% out.

- The arm's budget in `hands.rs` is 6,500 triangles where it was 1,600, and the lantern's is 8,600.
- A frame's limit in `look/mod.rs` is 42,000 triangles where it was 25,000 before this hand (`FRAME_TRIANGLES`): the heaviest frame without the kit has 41,756 with a can carried, 84,088 with the monster in view. The dream's limit in `tests/dream.rs` is 30,000 and a creature where it was 25,000 and a creature: its heaviest view has 79,413 and failed the old one.
- With kit 22 the six judged views have 77,830 to 159,238 triangles (a 131,164, c 122,498, d 121,566, e 77,830, g 114,832, h 159,238). No test limits a frame with the kit.
- Stored pictures that change and were not recorded again: every one that shows the player's arm, lantern or other hand, and every one with a shaded hanging lamp's bulb.

## The sleeve and the closed can, after the twentieth judge

Pictures before and after: `work/night-look/mine-next/judge20`; the trials are in `find` there.

**The stripes on the sleeve** in `17_open_s_shale` came from the relief of the weave, not from a shadow. One thing was changed at a time:

| Changed | The stripes |
| --- | --- |
| The arm and lantern throw no shadow | The same |
| Shadow slope bias of the bulbs 8 where it is 4 | The same |
| The lantern's beam throws no shadow | The same |
| The relief picture without the weave, all else equal | Gone: `find/cause-weave.png` |

A plain weave is a checker. Its diagonals are rows, the arm lies at about 40 degrees in the picture, so those rows lay level on the screen, four pixels apart. Where light only grazes the cloth, each row was lit or dark as a whole.

| What | Before | Now |
| --- | --- | --- |
| Thread | 1 mm | 0.7 mm |
| Height of the weave | 0.06 mm | 0.021 mm, half as steep |
| Crossings | all alike | each has its own height, so no row forms |
| Folds, painted coal and shade | 0.55 and 0.45 | 0.24 and 0.2 |
| Light on the arm with the lantern open | 0.2 of the bulb's share, 0.15 without a bulb | 0.5, and 0.8 without a bulb |
| Cuff | coal | more grime in patches, a worn pale edge |

The mesh and the shape of the folds are as they were.

**The closed can.** The shutter is a tin that slides up 9 cm, and the lamp's foot, 6.5 cm high, came out under it. A second, narrower tin now stays where the shutter was and covers the foot; the shutter slides up out of it on two steel rods held by clamps. Closed they overlap by 2 cm. `tools/hand/lower_tin.py` makes it without Blender, 100 triangles, in the shutter's own pictures. With the lantern quite open it lies hidden and is not drawn, so the open lantern is as it was. The tin darkens to 0.28 of its colour as it closes (`METAL_WHEN_CLOSED`).

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| How the closed can hides the foot | a longer shutter, which would hang lower when open; the lamp higher; two tins that slide in each other | two tins: the open lantern stays as it is, and the parts explain the movement | the `lower_tin` line in `hands.rs` |
| What shows the sliding | rods; a catch; nothing | two rods with clamps | `RODS_AT` in `lower_tin.py` |

**Still short:** in `16` the closed tin is flat in light, because only the small arm light reaches it.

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
| The hand on the fuel can | the hand over the handle and the forearm from the right; the old fist turned about the handle; the can lower, at the end of a hanging arm | the first: The Bunker's right arm comes in from the lower right corner too (`gameplay-demo/060s.jpg`). The can stands 5 cm lower and 5 cm further off in the hand's own centimetres than it did | `CAN_REST`, `CAN_ARM_PITCH`, `CAN_ARM_YAW` in `hands.rs`, `hand_can` in `holds.py` |
| How a thing is taken, poured and dropped | it moves in the half second of the reach; it is there or gone at once, as before | it moves. The rules still give and take it in the first tick | `last_deed` returns `None` |
| One hand for can, timber and crank | one mesh, half open; a mesh for each | one: 0.15 MB each in git | new poses in `holds.py` |
| The hand at a lever or a bell | reaches ahead, as it did; is led to the thing as at the crank | ahead: the rules do not say where a lever is held | - |
| The colour of the can in the hand | the red of the can on the ground; soiled as the mine's braces are | the red: the player must know it for the same can. It is the most coloured thing in those pictures, which rule 7 of the standard speaks against | `color` where `carried_can` is drawn |
| A frame's triangle limit without the kit | 25,000 as it was, with a hand of 2,400; close above what a frame has with this hand | 42,000, above 41,756 | `FRAME_TRIANGLES` in `look/mod.rs` and fewer triangles in `tools/hand` |

## Next step

Turn the wrist of `hand_lamp` in `tools/hand/holds.py` so that the fingers show round the wire as in `gameplay-demo/252s.jpg`, then deepen the sleeve's folds at the elbow (`FOLDS` in `tools/hand/folds.py`) and draw views a, c and h again.

## Credits

`assets/gen/hand/CREDITS.md`.
