# Bounced light for every level

A lamp lights the floor, the floor throws some of that light at the walls, and so a dark room can be read. The renderer cannot work that out while the game runs, so it is baked: worked out once, kept in a file beside the level, and drawn from there. This page is about baking a level made in the editor. How the light itself is worked out and drawn is in [phase-8-ambient-probes.md](phase-8-ambient-probes.md); the plan this follows is section 2 of [bunker-air.md](bunker-air.md), step B4.

It serves pass 9 of a level, final light.

## What a maker does

1. Right click on the floor, *Add > Light Box*. Under *Size* type the size of the room, from wall to wall and from floor to ceiling. View, *Triggers* outlines it.
2. *Edit > Bake Light*, or the button in Details of the box or of the World. The status line shows the share that is done, and work goes on meanwhile.
3. The picture changes. Ctrl+Z takes the light back as one step. Save writes it.

The World line in Details says `Light: baked`, `Light: older than the level`, `Light: not baked`, or what is wrong.

Without the editor, from the root of the engine:

```
cargo run --release -p tickora-level --bin bake_light -- templates/starter small_room
cargo run --release -p tickora-level --bin bake_light -- --check templates/starter
```

The first writes `levels/small_room.light.tkp`. Without a level's name it bakes every level that has a light box. The second bakes nothing, and ends with an error when a level's light is missing or old. The editor reads a file the command wrote within a second.

## In the level file

```json
{ "id": "light_box-9d1c", "kind": "light_box", "name": "Hall", "at": [400, 400, 125], "set": { "size": [800, 800, 250] } }
```

| Setting | Default | What it says |
| --- | --- | --- |
| `size` | 400, 400, 300 cm | The room, up to its walls, floor and ceiling |
| `bevel` | 30 cm | Width over which its light passes into that of the next box. Two thirds of it lie outside `size` |
| `offset` | 0, 0, 0 | Where the light is caught, counted from the middle. Move it when a pillar stands there |

A room gets one box, a long hall several side by side. Each box over a pixel costs time, so do not stack them.

## What is baked, and when it is old

| In the bake | Not in it |
| --- | --- |
| Meshes, simple shapes with their holes, doors as if shut | Creatures, loose things, drawers, lids, keys, items, animated meshes |
| Point and spot lights, each in a set of its own, also one that starts unlit | The player's lamp, models and glow of lamps |
| `ambient` of the world | Stains, bumps, fog, exposure, grading |

A change to anything on the left makes the light old; a name, a picture's size, `flicker`, `lit` and all on the right do not. Each lamp has its own set, so a lamp that is put out or wavers takes its bounced light with it. The simulation never reads the file: a level with light and one without have the same state hash.

## How it is built

- `tickora-level/src/baking.rs` turns a level into what `tickora-render/src/bake.rs` takes. The editor, the command and the packager all use it, so they agree on what is old. What only the game or only the editor adds to a level is left out for the same reason.
- `Edit::Light` keeps the bytes in the project. That gives undo, saving, *Save Level As*, Play and the link with an agent, as for scripts.
- The bake runs on a thread of its own with all processors but one. A finished bake waits until a drag or a typed value is done. Whether the light is old is looked up beside the editor too, after each step.
- `ProbeField::near` takes the 96 nearest boxes, and the farthest tenth of the reach fades, so none blinks out.
- The packager runs the command with `--check` when a level has a light box or a light file, and stops with its words.

## What it costs, and what it gives

| | Measured |
| --- | --- |
| Baking the small room of the starter, 8 by 8 metres, one box and one lamp | 0.007 to 0.009 s on GitHub's Linux machine, the same with 1 and 4 threads; the file has 336 bytes |
| Drawing 96 boxes at 1920x1080 | 0.40 ms on an RTX 3060, about 0.57 ms on a GTX 1080 by the ratio 1.43. Measured before, for the mine; not again for a level |

In the small room the bounce is weak, because its lamp and the player's lamp reach nearly everything. With the player's lamp lit, a corner at eye height went from 58 to 59 of 255 in red. With it out, the corner of the ceiling went from 47 to 52, and in every colour by less than in red. It shows most where no lamp shines straight: in a room lit by one spot the walls outside its beam rise from black.

## What the decision records say about it

| Record | Here |
| --- | --- |
| 0001, hashed state | Baked light is only drawn. The simulation neither reads nor hashes it |
| 0004, baked files in git stay small | One room is 336 bytes. `*.tkp` is binary in `.gitattributes`. The file lies beside its level, not under `assets/gen/` |
| 0005, one list of commands | A bake is a step in the list person and agent share. An agent has no tool to start one yet; it can run `bake_light` with the editor closed |
| 0006, one file for each level | The level is still one file, and all a person decides is in it. The light file is made from it, like the `.tkc` file, and can be deleted and baked again |
| 0021, the open editor holds the level | It holds the light too, until Save |
| 0024, the rules of a level live in the engine | Reading the file and working out the light of a frame are in `tickora-level`. The starter only says how bright each lamp is, which moves with the rest of its rules |
| 0025, loose files | The light is one more loose file. No pack is read yet |

No new library or crate. The file is the format of `probes.rs`, with two limits raised so that each lamp can have a set: 256 sets instead of 64, and names of 96 bytes instead of 64. New are the ending `.light.tkp`, the kind `light_box`, the project command `light` and the program `bake_light`; the first two are named in the plan, step B4. Felipe has not decided on them; see the choices below.

## Mistakes and what is said

| Mistake | Message |
| --- | --- |
| Old file, when packing and in the editor's warnings | `levels/cellar.light.tkp is older than the level. Bake the light again.` |
| Light boxes and no file, when packing | `levels/cellar.level.json has light boxes and its light was never baked. Bake it.` |
| Box inside a wall | `light_box "Hall": more than a quarter of what it sees is the inside of walls. Move it or set its offset.` |
| Turned box | `light_box "Hall": a light box lies along the level and cannot be turned. Set its turn to 0.` |
| More than 96 boxes | `12 light boxes are too far away to be drawn; the nearest 96 are` |
| Level drawn with letters | `A level drawn with letters cannot be baked: its walls are made by the game.` |

## Choices left for Felipe

The forms come first: they are his to decide, and the branch is not joined before he has.

| New form | Built | Other options | What Amnesia does | How to undo it |
| --- | --- | --- | --- | --- |
| Kind `light_box` | An object a person places in the level | Boxes laid by themselves, one for each room; settings on the existing `area` | Boxes laid by hand in its editor | Remove `light_kind.rs` |
| Its settings `size`, `bevel`, `offset` | These three | Only `size`; also a strength for each box | Has a bevel and a weight | Remove the setting in `light_kind.rs` |
| File `levels/<name>.light.tkp` | Beside the level, kept in git, in the existing probe format | Under `assets/gen/` with the other baked files; not kept in git and baked when packing; inside the level file, against record 0006 | Baked in advance; how the file is kept was not found | `LIGHT_ENDING` and `light_of` in `light_file.rs` |
| Limits of the probe format: 256 sets, names of 96 bytes | Raised from 64 and 64 | Keep 64, so at most 63 lamps in a level, and number the lamps | Not known | The two constants in `probes.rs` |
| Project command `light` | A bake is a step with undo, and goes to an agent as text | Write the file at once, with no undo | Not known | Remove `Edit::Light` |
| Program `bake_light` | In `tickora-level` | A part of the packager only | Not known | Remove the file |

The rest is built as the first option and can be changed.

| Choice | Built | Other options | What Amnesia does | How to undo it |
| --- | --- | --- | --- | --- |
| Where the box ends | `size` is the room; the fade lies outside | `size` includes the fade, as the mine's boxes and the plan in `bunker-air.md` have it: a box as large as the room then leaves its walls dark | HPL3 has `Bevel` and `Weight`; how they are counted is not documented | `PART_OF_THE_BEVEL_OUTSIDE` in `baking.rs` to 0 |
| Width of the fade | 30 cm, so 20 cm reach past a wall | 75 cm, as in the mine: softer between two boxes, and it leaks through thin walls | Not known | The default in `light_kind.rs` |
| Sets | One for each lamp | One for a room, faded by scripts | One for an area, with a name | `Baking::of` |
| Light boxes without a baked file, when packing | Stops | A note, and the package is made | Not known | `wrong` in `bake_light.rs` |
| Levels drawn with letters | Refused | The game hands its walls to the command | Has no such levels | Pass `added` through `Baking::of` |
| Starter levels | None has a light box, so its stored pictures and hashes stay | Bake the small room and show it off | Every wing of The Bunker is baked | Add a box and run the command |
| A bake by itself after each change | Not built; the World line and a warning say it is old | `bake_by_itself` in the plan | Baked by hand in the editor | |
| Laying boxes by itself | Not built; boxes are placed by hand | *Lay boxes* in the plan | Laid by hand, 37 in one wing | |

## Limits

- A mesh around a point light blocks it. Put the light below the lamp's mesh, or give the light its `model`, which the bake leaves out.
- A door that opens does not change the light behind it.
- A lamp with a pattern cannot be baked. No level can have one yet.
- Two boxes in rooms with a wall thinner than 20 cm between them leak into each other. A smaller `bevel` stops it.
- Changes of the light file while the game plays show at the next Play.

## Next step

Felipe decides on the forms above; until then nothing is joined. Later, if he wants it: a tool with which an agent bakes in the open editor, a box laid by itself in each room, and the starter's small room baked and shown once Felipe agrees.
