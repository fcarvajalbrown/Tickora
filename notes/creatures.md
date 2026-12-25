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

- **Seen first:** a long pale face near the floor and one white eye.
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

`tools/creatures/build.sh NAME` runs Blender without a window. Each creature is one Python file: a skeleton, a sculpture built from distance fields (the hide is a folded sheet), its colours and its poses. The script then lowers the sculpture to even triangles (`remesh.py`), bakes colour and relief at 1024, binds it to the skeleton and writes one GLB for each pose to `assets/gen/creatures`. The Blender file with the rig goes to `work/creatures/NAME/NAME.blend`, which is not in git and comes back by running the script.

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

What the pictures show: from the ledge the chasm reads as his own gallery grown giant, with the barred daylight at its end. Weak: the rock texture repeats on the far wall, seen when looking back; the sea is dark and hardly seen to move; the water of the stable reads as a pit with a gallery below it more than as water; the bells are faceted from near. Nobody has played it or listened to it.

## Next step

**Step 8, the Blind Mare in the dream.** Replace `StandIn` in `crates/tickora-mine/src/dream/stand_in.rs` by a `Hunter` with `sight_lit_cm` and `sight_dark_cm` at nought. Every bell, clank, step, lamp click and fall already calls `noise::emit` with the player as its instigator. `Place::lair` is where she waits, `Sleep::woken` when she may come, `Dream::beast_fell` what tells the endings apart. `drop_the_stand_in` is the fall. She needs her clips, sounds, a body in `look/dream.rs`, and a bot that does not know where she is. The heaviest view leaves her 3,713 triangles under 25,000 and she has 5,918: cut the cage's view first. Step 9 then adds the words of both endings; `dream/words.rs` holds English and Spanish, and the game shows English only.

## How to see the Mare

- Pictures: `mine_shot --idea NAME [VIEW...]`, built with `--features creature-ideas`. `NAME` is `mare`, or `now` for the Stooper.
- In the game: build `coal-mine` with `--features creature-ideas` and set `TICKORA_CREATURE` to a name. Not played by anybody yet.

## What each still needs

- **Mare:** clips, rules and sounds. It swaps still poses.
- **Stooper:** a person to play against it and listen. Its feet slide a little when it turns.
- **Hide:** a person to be startled by it and to listen to it. Its crawl could show more of its body.
- **Mare:** it is low and carries its head down, so from the front at 5 to 10 m it is only a pale face; in side view it nearly fills the width of a gallery.

## Counts

| Creature | Triangles | Textures | Poses |
| --- | --- | --- | --- |
| Stooper | 5,960 | colour and relief, 1024 | 7 clips |
| Hide | 2,416 | colour and relief, 1024 | 6 clips |
| Mare | 5,918 | colour and relief, 1024 | 5 |

`check.py` finds every pose closed, with no crowded edge and no flipped triangle. Thin triangles (quality below 0.2) remain: 28 to 30 on the stooper, 16 to 71 on the hide, 82 to 97 on the mare. The largest fan is 12 triangles.
