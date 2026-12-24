# Three creatures for the mine

Felipe turned down the four-legged mass of coal and shale. These are three new ideas for him to pick from. All three are fiction: none is presented as part of the history of Lota or of the mine, and none shows a miner or a victim.

Pictures: `work/creatures/creatures.png` in the worktree, not in git. No winner has been picked.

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

## How to see them

- Pictures: `mine_shot --idea NAME [VIEW...]`, built with `--features creature-ideas`. `NAME` is `stooper`, `hide`, `mare`, or `now` for the present one.
- In the game: build `coal-mine` with `--features creature-ideas` and set `TICKORA_CREATURE` to a name. Not played by anybody yet.

## What each still needs

- **All:** animation. The engine has no skeletons, so they swap still poses. Sounds are the present creature's.
- **Stooper:** the family of tall pale figures is well known in horror; the hands on the roof and the missing eyes have to carry it.
- **Hide:** seen from the side it is thin, and while it crawls it can read as a bat.
- **Mare:** it is low and carries its head down, so from the front at 5 to 10 m it is only a pale face; in side view it nearly fills the width of a gallery.

## Counts

| Creature | Triangles | Textures | Poses |
| --- | --- | --- | --- |
| Stooper | 5,960 | colour and relief, 1024 | 5 |
| Hide | 5,716 | colour and relief, 1024 | 5 |
| Mare | 5,918 | colour and relief, 1024 | 5 |

`check.py` finds every pose closed, with no crowded edge and no flipped triangle. Thin triangles (quality below 0.2) remain: 28 to 30 on the stooper, 16 to 71 on the hide, 82 to 97 on the mare. The largest fan is 12 triangles.
