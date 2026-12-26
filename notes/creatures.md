# Three creatures for the mine

Felipe turned down the four-legged mass of coal and shale, saw these three and chose them all, each for its own purpose: `docs/design/creatures.md`. All three are fiction: none is presented as part of the history of Lota or of the mine, and none shows a miner or a victim.

## The three ideas

### The Stooper

Something far too tall for the galleries lives in them folded over, holding itself up by the roof timbers with very long hands. It has no eyes, only skin where they should be.

- **Seen first:** pale fingers hooked over a beam, before the head hanging below them.
- **Searching:** both palms go to the timbers and its ear turns to the rock, mouth open.
- **Hunting:** the back flattens, the head comes up and it hauls itself forward along the roof and floor.
- **Avoiding light:** it folds small and puts its hands between the light and its face.

### The Hide

A flayed skin that is alive: a wet sheet as wide as the gallery, with claws along its hem and a round mouth in the middle of its pale side. It crawls on the roof and hangs across the way like something left there to dry.

- **Seen first:** a wet shine where the gallery should go on.
- **Searching:** it hangs from the roof and lifts its lower hem to feel the air in front of it.
- **Hunting:** it runs along the roof, reaching from beam to beam.
- **Avoiding light:** it pulls its hem in under itself and shrinks against the roof.

### The Blind Mare

A pit horse that was never brought up, starved and blind, with a pale face, a neck that is too long and hooves split into horn fingers. From afar it is only a horse; closer, the parts are wrong.

- **Seen first:** a long pale face, carried high, and one white eye.
- **Searching:** it lifts a foreleg, stretches its neck to one side and tastes the air with its jaw open.
- **Hunting:** its head goes down and forward and it stalks like a cat.
- **Avoiding light:** it turns its face back against its own flank.

## What the research says, and what was taken from it

| Finding | Source | Used for |
| --- | --- | --- |
| Take something normal and add a disturbing twist; the face disturbs most; a body that looks forced out of shape | [1] | The mare is a horse first; the stooper is a person first |
| Monsters should relate to the theme; the player should be able to form a model of them without it becoming mechanical | [2] | Each pose says one thing: rest, search, hunt, avoid |
| Much of the fear of the Bunker's beast is how little of it is seen, and the claw that comes out of a tunnel first | [3] | Each creature has one part that is seen before the rest |
| A silhouette should rest on one or two ideas and still read when filled with black or partly hidden; a pale figure reads better in the dark | [4] | One dominant idea each: too tall, a sheet, a horse |
| El Cuero, a living hide of southern Chilean folklore that wraps its prey; popular retellings give it claws along its edge | [5], [6] | The hide |
| Oreste Plath's book on the folklore of coal has a section on the horses inside the mine | [7] | The mare. Only the contents were read: the pages refused automated reading |

The three are not taken from any one game. The hide's legend belongs to rivers and lakes, not to mines; moving it into an undersea mine is ours. The horse as a monster is ours too: no source found tells such a legend at Lota.

1. Thomas Grip on the first Amnesia's monster: <https://gamedeveloper.com/art/amnesia-the-dark-descent-birth-of-a-monster-part-1->
2. Thomas Grip on SOMA's monsters: <https://gamedeveloper.com/design/the-tricky-design-problem-of-i-soma-i-s-memorable-monsters>
3. Dread Central on the Bunker's beast, read as a search summary: <https://www.dreadcentral.com/editorials/492723/monster-mania-the-beast-is-frictionals-best-creation-yet/>
4. GameTyrant on silhouettes, read as a search summary: <https://gametyrant.com/news/why-great-video-game-monsters-are-recognizable-at-a-glance>
5. Cuero: <https://en.wikipedia.org/wiki/Cuero_(legendary_creature)>, read as a search summary
6. Chilevision, legends retold, read as a search summary: <https://www.chilevision.cl/noticias/tendencias/de-la-rubia-de-kennedy-a-el-caleuche-cinco-historias-de-terror-chilenas-para-recordar-en-halloween/>
7. Oreste Plath, Folclor del carbon, contents as shown by the search: <https://uchile.cl/cultura/oplath/antologia/notasfolkcarbon.html>

## How they are made

`tools/creatures/build.sh NAME` runs Blender without a window. Each creature is one Python file: a skeleton, a sculpture built from distance fields (the hide is a folded sheet), its colours and its poses. The script then lowers the sculpture to even triangles (`remesh.py`), bakes colour and relief at 1024, binds it to the skeleton and writes pictures and GLBs to `work/creatures/NAME/made`, never over what the game loads; they are copied to `assets/gen/creatures` once judged. The Blender file with the rig goes to `work/creatures/NAME/NAME.blend`, which is not in git and comes back by running the script.

- The skin texture and relief start from Poly Haven's `leather_white`, CC0, <https://polyhaven.com/a/leather_white>. Colour, wear and all other relief are generated.
- `check.py` reads the GLBs and fails on an open edge, a crowded edge, a flipped triangle or more than 6,000 triangles.
- `sheet.py` lays out the contact sheet.

## The Stooper is in the game

- `bash tools/creatures/build.sh stooper` makes the body, `bash tools/creatures/animate.sh stooper` records the clips of `clips()` in `stooper.py` and writes `stooper.glb` with skeleton, weights and clips. The build also writes five still poses, which the game no longer uses.
- `mine_shot --creature` and `mine_shot --walk` draw it; `creature_cost` measures it.
- Not played or heard by a person yet.

## The Hide is in the game

- Small, like a bat, as Felipe said: 75 cm open. It startles, puts the lantern out and calls the Stooper. It cannot kill. Rules: `docs/design/creatures.md`.
- `bash tools/creatures/build.sh hide`, then `animate.sh hide`, make `hide.glb`, 2,416 triangles, 30 bones, 6 clips. The model is as large as before; `SCALE` in `creature/hide.rs` makes it small.
- `mine_shot --hide [NAME...]` draws it at 2, 5 and 10 m and in frames of each clip. `creature_cost hide` measures it. `mine_bot scenarios hide` writes `scenarios/mine-hide.json`.
- Sounds `hide_tap`, `hide_flap` and `hide_scream` come from `specs/mine/synth.json`, levelled with Keel's meter to -31, -26 and -16 LUFS.

Playtest, 1,000 seeds each, wins before and after it:

| Bot | Seeds | Before | After |
| --- | --- | --- | --- |
| `careful` | 0 to 999 | 94.1% | 93.9% |
| `human` | 0 to 999 | 47.7% | 45.0% |
| `human` | 1000 to 1999 | 48.7% | 43.2% |

- No dead end, and it never let go of the roof during a hunt. It startles in about half of the runs, 0.6 times a run.
- A scream heard 60 m away took the human-like bot to 39.3%, and 42 m to 40.2%. At 27 m it won 47.4% but the Stooper almost never came. 33 m is between.
- The bots do not look up, wait, or hold the lantern on it, so a person has it easier.

The heaviest view it can be in has 24,980 triangles with a can in hand, 20 under the limit of 25,000 that `look` tests: whatever is added next to the galleries must be paid for.

What the pictures show: hanging it reads as a bat at 2 and 5 m in the lantern's light, and in the face it fills the view. At 10 m, or with no lantern, it can hardly be seen. While it crawls it is seen edge on and reads as a scrap of cloth.

## The dream, step 7

Built as `docs/design/creatures.md` says under "The dream as built". `mine_shot --dream [NAME...]` draws it, `creature_cost dream` measures it, `mine_bot scenarios dream` writes `scenarios/mine-dream.json`, and `bots::dreamer` plays it both ways.

What the pictures show: from the ledge the chasm reads as his own gallery grown giant, with the barred daylight at its end. The far wall now has seams of coal and slate instead of a grid; a soft repeat can still be made out when looking back. The stable has a gravel bed under its rails with water beside it. Still weak: the sea reads as wet stone more than as water, and the bells are faceted from near. Nobody has played it or listened to it.

Far stalls and far rails have a light mesh of their own, which pays for the Mare. `no_view_of_the_dream_is_too_heavy` puts her awake in every view.

## The Mare, step 8

Her rules, speeds and the bot's results are in `docs/design/creatures.md` under "The Mare as built".

- Body and clips: `bash tools/creatures/build.sh mare`, then `bash tools/creatures/animate.sh mare`. Six clips: stand, listen, walk, hunt, strike, fall.
- Sounds: `mare_*` in `specs/mine/synth.json` and `specs/mine/bake.json`, levelled with Keel's meter. They stand last in the bank, so older hashes hold.
- Pictures: `mine_shot --mare [NAME...]`. Cost: `creature_cost dream`. Scenario: `mine_bot scenarios dream`, seed 3, in which she falls with a gangway.
- What the pictures show: at 2, 5 and 10 m, in front, from the side and at a quarter, she reads as a pale starved horse first and wrong second. Across the chasm she can be made out at 25 m. At 48 m the haze leaves only a pale mark, and she is found by ear.

## The endings, step 9

Built as `docs/design/creatures.md` says. `mine_shot --dream ending` draws both last pictures, and `both_endings_are_reached_from_the_first_step_in_the_mine_to_the_last_picture` in `tickora-mine-mcp/tests/dream.rs` plays from the first step to each. The menus, prompts and endings exist in English and Spanish, chosen on the Display page; the `screens` example of `coal-mine` draws every screen with `en` or `es`. Nobody has played either ending by hand.

## The lantern's shutter

`lantern.rs` says what each light reaches, and every creature asks it. The state is part of `Lamp`, so it is hashed and saved. The agent sends `{"type": "shutter"}`. `mine_shot NAME ROW COLUMN YAW PITCH glow` draws the open lamp and `lamp` the beam. `mine_bot scenarios light` writes the same place with the glow, the beam and the dark.

Playtest after it, 1,000 seeds each. The bot opens the shutter when it thinks the Stooper is far and closes it when it is near; `no-shutter` keeps the beam:

| Bot | Seeds | With the shutter | Never touching it |
| --- | --- | --- | --- |
| `human` | 0 to 999 | 40.9% | 45.2% |
| `human` | 1000 to 1999 | 42.3% | 45.8% |

- All 2,000 seeds: 41.6% (39.5 to 43.8) with it, 45.5% (43.3 to 47.7) without. `careful` wins 93.4% of seeds 0 to 999. Before the shutter: 45.0% and 43.2%, `careful` 93.9%. Nothing was retuned.
- For this bot the glow costs more than it finds: it cannot feel lost or look round a room, which is what the glow is for. Only a person can say whether it earns its place.

## Faults of the mine mended after the review before main

`mine 0` to `mine 8` and `determinism 0` of `notes/review-before-main.md` are mended, each with a test that fails without its mend.

- START on the title sends a new command, `begin`, which also leaves the dream; `restart` in the dream still wakes him in the stable. The mine's tools take `{"type":"begin"}`.
- The hash of the dream now holds the shutter he wakes with. Hashes of runs that reach the dream differ from before; no scenario holds one, so none was recorded again, and every picture still matches on Windows.
- Not tried with a real controller or by a person.

## Next step

The detailed models: `docs/design/detailed-creatures.md`, under "To run, in this order".

**Close the checks of the shutter.** They stopped, first for a full disk and then because Felipe was playing. The crates touched are tested one by one; still to run:

1. The debug tests of the whole workspace on Windows. The last run was stopped part of the way: its failures were a full disk (three in `tickora-collision`, not run again) and a mesh that is now baked.
2. On Linux, first record the goldens again (`scenario --record` with `mine-look`, `mine-look-monster`, `mine-hide` and `mine-dream`): they show the shutter before it became a closed, wider mesh. Then test `tickora-app`, `tickora-mine`, `tickora-mine-mcp`, `tickora-assets` and `coal-mine` on Linux.
3. `effect_cost --lantern 100 1920 1080` on a quiet PC: the lantern out, its beam and its glow. Never measured.
4. `screens 720 work/shots/endings/es es` and the same with `en`: the Spanish pictures are older than the shutter, and both show the old prints of the ending.
5. The hoofprints could be brighter: they are wet, but still nearly black on the ground.

Then a person plays the mine from start to finish, with the shutter and a controller, in both languages, and listens to the Mare, the shutter and the endings.

## How to see the Mare

- Pictures: `mine_shot --idea NAME [VIEW...]`, built with `--features creature-ideas`. `NAME` is `mare`, or `now` for the Stooper.
- In the game: build `coal-mine` with `--features creature-ideas` and set `TICKORA_CREATURE` to a name. Not played by anybody yet.

## What each still needs

- **Mare:** a person to play against her and listen to her.
- **Stooper:** a person to play against it and listen. Its feet slide a little when it turns.
- **Hide:** a person to be startled by it and to listen to it. Its crawl could show more of its body.

## Counts

| Creature | Triangles | Textures | Poses |
| --- | --- | --- | --- |
| Stooper | 5,960 | colour and relief, 1024 | 7 clips |
| Hide | 2,416 | colour and relief, 1024 | 6 clips |
| Mare | 5,918 | colour and relief, 1024 | 6 clips |

`check.py` finds every pose closed, with no crowded edge and no flipped triangle. Thin triangles (quality below 0.2) remain: 28 to 30 on the stooper, 16 to 71 on the hide, 82 to 97 on the mare. The largest fan is 12 triangles.
