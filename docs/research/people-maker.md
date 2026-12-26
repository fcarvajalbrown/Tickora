# People for a game, made without an artist

Can people made from MakeHuman's free data become a feature of Tickora, for anybody who makes a game? Research for step 2 of `game-production-steps` (references and art rules) and for steps 1 to 3 of a character. Nothing was built.

**Answered by Felipe since:** the faces are tested first; then the text file, which belongs in 1.0; then the panel with sliders, if there is time. Cut-out materials have been built since too, so what this page says about waiting for them is past. `tools/miner` is on `overnight/joined-3`.

## Short answer

- **Yes, and without MakeHuman, Blender or Python installed.** The data are plain text lists that say how far each point of one body moves. Three projects already read them outside MakeHuman, one of them in Rust.
- **Recommended: way 2, a person as a small text file that the engine turns into a model, then way 3, the panel with sliders, on top of it.**
- **The body is the easy half. Clothes are the hard half.** The free clothes are modern and tight. A horror game needs coats, wide trousers, aprons and uniforms, and somebody has to make those once.
- **The one risk is the look at 2 m.** No face from these data has been judged in our light. One evening answers that, and nothing should be built before it.
- **When:** before 1.0, but not before cut-out materials (0.8.0), because hair, brows and lashes need them. The panel belongs beside 0.19.0, when placed models get skeletons. Whether it is in 1.0 at all is Felipe's decision.

How to read the claims: **maker** is what the makers say, **users** is opinion, **measured** was counted here from the files already on disk, **excerpt** was read only in a search result and not on the page. Counts from GitHub are of the day of this research.

## 1. What is what today

Felipe heard right: there is a new standalone program, MakeHuman 2. It is not the Blender add-on turned standalone. Both live side by side, by partly the same community.

| | MakeHuman 1 | MPFB 2 | MakeHuman 2 |
| --- | --- | --- | --- |
| What | The old standalone program | Add-on for Blender | New standalone program, meant to replace the old one (maker, [README](https://github.com/makehumancommunity/makehuman2)) |
| Who | MakeHuman Community | MakeHuman Community; Joel Palmius merges the work ([commits](https://github.com/makehumancommunity/mpfb2/commits)) | Black-Punkduck, 655 commits against 6 by three others ([contributors](https://github.com/makehumancommunity/makehuman2/graphs/contributors)); Elvaerwyn is named with him on [Steam](https://store.steampowered.com/app/4676360) |
| Last release | 1.3.0, May 2024 ([releases](https://github.com/makehumancommunity/makehuman/releases)) | 2.0.18, October 2026; seven releases within a year ([news](https://static.makehumancommunity.org)) | Alpha 2, May 2026 ([releases](https://github.com/makehumancommunity/makehuman2/releases)); free on Steam in Early Access since June 2026; the README says Alpha 3 |
| Alive? | No commit since 2024. Work "effectively ceased" ([CG Channel](https://www.cgchannel.com/2025/03/check-out-open-source-blender-character-generation-plugin-mpfb-2), excerpt) | Very: 96 commits in the last three months | Yes, but on one man: 3 commits in the main repository in the same months, more in the [community's own repositories](https://github.com/makehuman-2) |
| Open faults | 66 | 89 | 3 |
| Stars | 1,733 | 952 | 113 |
| Language | Python | Python, inside Blender 4.2 or newer | Python with PySide6 and OpenGL |
| Systems | Windows, Linux, Mac | Wherever Blender runs | Windows on Steam; from source also Linux and Mac |
| Without a window | Not in the program as far as found; somebody made a [command line copy](https://github.com/severin-lemaignan/makehuman-commandline) | **Yes.** `tools/miner` does it, and the project [tests itself that way](https://github.com/makehumancommunity/mpfb2/blob/master/test/execute_tests_headless.bash) | **No option for it.** Its command line has no export ([README](https://github.com/makehumancommunity/makehuman2)). A running window answers a socket with four requests: hello, get character, the same in binary, randomize ([source](https://github.com/makehumancommunity/makehuman2/blob/main/core/apisocket.py)) |
| Saves | Several formats | What Blender saves, glb too | glb, OBJ, STL, BVH and its own format for Blender ([source](https://github.com/makehumancommunity/makehuman2/tree/main/core)) |

- The community's forum and its web store of shared clothes were closed for good in autumn 2026. Talk moved to Discord ([news](https://static.makehumancommunity.org)). The packs moved to files and to [GitHub](https://github.com/makehuman-2). A feature of ours must not download from them while a game maker works: it needs its own copy.
- Neither program should be a part of Tickora. MPFB needs Blender (our build takes about three minutes a pose), and MakeHuman 2 cannot be driven without its window.

## 2. What comes out

### The parts

| Part | What there is | Source |
| --- | --- | --- |
| Body | One mesh of 26,756 triangles for every person, plus hidden helper shapes that clothes are fitted to | measured |
| Coarser bodies | 3,140 and 1,460 triangles | measured |
| Shape | Sex, age from baby to old, muscle, weight, height, proportions, three ancestries that mix; then about 800 small changes, face included, some for left and right apart | measured, MPFB 2.0.18 |
| Face | Head shape, forehead, brows, eyes, nose, mouth, ears, cheeks, chin, neck: 290 changes | measured |
| Expressions | 102 face movements | measured |
| Skins | 20 ordinary ones, young, middle-aged and old, one colour picture each. The old man's has no normal map | measured, system pack |
| Hair | 10 cuts, 1,050 to 8,474 triangles, cards with holes in the picture | measured |
| Clothes | 12 outfits of 3,240 to 16,672 triangles, 6 shoes, 2 hats in the system pack; more in the other packs | measured |
| Skeletons | 163 bones; 53 made for games; 52 named as Mixamo's | measured |
| Stoop | **No slider for it.** A bent back is a pose of the skeleton, as `poses.py` in `tools/miner` does it | measured |

**Triangles are badly spread for a game.** Of the 26,756, about 8,600 are head and neck, 6,400 hands and wrists, and 4,300 feet (measured, by the strongest bone of each triangle). That is the trouble our miner had with his hands. Two mends exist: throw away the skin below clothes, which the clothes files already list, and use the 3,140 body with the good head and hands only for people who come close.

### How good it looks

Pictures looked at for this page:

| Picture | What it shows |
| --- | --- |
| Our miner, `work/miner/sheets/miner_sheet.png`, not in git | At 4 and 8 m, in a flame, a man. At 2 m the posture and the cloth carry him. **The face was never judged:** every head is turned or under a cap. Cap, clothes and dirt are ours, only the body is theirs |
| [VRM Avatar Maker's ten people](https://github.com/ffunch/vrm-avatar-maker/blob/HEAD/docs/avatars.jpg) | The nearest to what a panel of ours would give from the free data alone. In plain light: shop dolls. Clothes lie on the body like paint, hems are straight, faces are calm and alike |
| [Humanizer in Godot](https://github.com/NitroxNova/humanizer) | The same t-shirt and jeans as everywhere, smooth skin |
| [MakeHuman 2's screenshots](https://store.steampowered.com/app/4676360) | Better skin and hair in a lit studio, still a doll |
| [Rocketbox's sample](https://github.com/microsoft/Microsoft-Rocketbox/blob/HEAD/Docs/AvatarsSample.jpg) | Clearly better faces and clothes than all of the above, from 10,000 triangles. Made by artists, and no sliders |

My judgment, for a dark first-person game at 2 m: **the body is good enough, the skin is good enough under dirt and a flame, the free clothes are not, and the face is unknown.** Doll faces are less of a loss in horror than elsewhere, but only if the maker wants them.

What users say:

- "Overwhelmingly the most pain-free" of several free makers; another finds the clothes "a bit limited" and the hair "not great" ([reviews](https://extensions.blender.org/add-ons/mpfb/reviews/), excerpt).
- Clothes "don't fit right" and get redone in Blender ([Godot forum](https://godotforums.org/d/30253-creating-a-character-for-games-in-godot-using-makehuman), excerpt).
- Not as real as MetaHuman ([Blender Artists](https://blenderartists.org/t/metahuman-creator-for-blender/1314078/3), excerpt).
- No thread was found that judges the faces in a game, for or against.

### Games that used it

- Kalaban, sold on Steam in 2016: people from MakeHuman "as modeling them all by hand would take way too much time", with hand painted textures, turned into small flat pictures ([its maker](https://gamedeveloper.com/design/character-design-in-kalaban)). It says nothing about 2 m.
- Two makers on itch.io say in comments that they used it ([one](https://itch.io/post/9007204), [another](https://itch.io/post/8615818), excerpts; games not confirmed).
- **Not found:** a first-person horror game that names it. Horror teams that say what they used name others, such as [Character Creator](https://discussions.reallusion.com/t/showcase-spotlight-how-three-developers-without-an-art-team-built-a-cinematic-horror-game/16728).

## 3. The data, read by the engine itself

### What the files are

| File | Content |
| --- | --- |
| `base.obj` | 19,158 points, body and helpers, in an ordinary format |
| `*.target.gz`, 1,258 of them | Lines of a point's number and how far it moves in x, y and z. A person is the base plus a weighted sum of some of them |
| `macro.json` | Which targets belong to an age, a weight and so on, and how they mix |
| `rig.*.json`, `weights.*.json` | Bones placed by points of the mesh, so the skeleton follows the shape by itself |
| `*.mhclo` with an `.obj` | For each point of a garment: three points of the body, three weights and an offset. So a garment follows any body. It also lists the skin to hide |

**This is the good news about sliders:** age or weight changes move body, bones and clothes together, by sums and nothing else. No simulation, no Blender.

### How large

| | Size |
| --- | --- |
| All targets as they come | 38.7 MB |
| The same in a packed form of 8 bytes a move, then compressed | 48.6 MB, 20.9 MB compressed |
| Adults only, without breast, genital and lopsided targets | 28.4 MB, **11.4 MB** compressed |
| What VRM Avatar Maker ships: children to old people, a few face sliders, bones | about **2.3 MB** compressed ([its files](https://github.com/ffunch/vrm-avatar-maker/tree/HEAD/web/assets)) |
| Skins | 89 MB as PNG, 3 to 5 MB each |
| Clothes of the system pack | 139 MB, nearly all pictures |

The first three were measured with a small script that only read the files. A download would carry the 2 to 11 MB of shapes and a few skins and clothes; the rest is an extra pack.

### Who has already written it

| Project | Language | State | Use for us |
| --- | --- | --- | --- |
| [Humentity](https://github.com/emberlightstudios/Humentity) | **Rust**, for Bevy | 28 stars, 92 commits since October, not on crates.io. MIT or Apache | Reads targets, macro rules, clothes, bones and weights; fits the skeleton; hides skin; makes coarser versions. **First choice to port.** Tied to Bevy's assets and entities, so the readers and sums are taken, not the plugin |
| [VRM Avatar Maker](https://github.com/ffunch/vrm-avatar-maker) | JavaScript | New, 12 stars. MIT | The whole idea working in a browser: sliders, clothes that follow, random person, glb. Its core is [one short file](https://github.com/ffunch/vrm-avatar-maker/blob/HEAD/web/lib/avatar-core.js). **The clearest thing to read, and its packed format is the one to copy** |
| [Anny](https://github.com/naver/anny) | Python, PyTorch | 711 stars, active. Apache | The same data with clean mixing rules and a 104 bone skeleton. A check for our sums. [anny-maya](https://github.com/enriquevelmai/anny-maya) did it again without PyTorch |
| [burn_human](https://github.com/mosure/burn_human) | Rust | 10 stars. Apache | Anny in Rust, on a machine learning library. Too heavy |
| [oxihuman](https://crates.io/crates/oxihuman) | Rust | On crates.io, 126 downloads. BUSL | Reads the same files. Its page says the helper shapes stay in what it exports. Not needed beside Humentity |
| [Humanizer](https://github.com/NitroxNova/humanizer) | GDScript | 304 stars, quiet since November 2025. AGPL | Shows the panel inside an engine's editor |
| [makehuman-js](https://github.com/makehuman-js/makehuman-js) | JavaScript | 336 stars, stopped | Older proof |

By the rule "reuse before writing": **port the readers and sums from Humentity, check them against MPFB's own result, and take the packing from VRM Avatar Maker.** No crate fits as it is, because each brings an engine or a machine learning library with it.

### What stands in the way in Tickora today

| Need | Today | Comes with |
| --- | --- | --- |
| Holes in pictures, for hair, brows, lashes | Built, with hard edges (`docs/design/surfaces.md`) | Nothing |
| Skeletons on placed models | Left out on import; bones move from Rust code only (`crates/tickora-render/src/skin.rs`) | 0.19.0 |
| Skin with its own shine | Built, metal and roughness | Nothing |
| Loose cloth that hangs | Blender did it for the miner; the engine has none | 2.0.0 |

So a person who **stands or sits still in a chosen pose** is possible first, as an ordinary mesh. That is also cheap: a still mesh costs the processor nothing each frame, while 48,000 moving triangles cost about 2.4 ms (`docs/design/frame-time.md`).

**The way round loose cloth:** a garment only has to be made once. We hang a coat in Blender on one body, tie it to the body in MakeHuman's own clothes format, and it follows every other body in the engine. Its folds do not change with the pose. That is worse than the miner's five simulated poses and better than painted jeans. How far the body can bend before it shows is not known.

## 4. Others beside it

Terms are the word on their own page.

| | Without a window | Look | Clothes | Skeleton | Terms | For us |
| --- | --- | --- | --- | --- | --- | --- |
| MakeHuman data | Yes | Body good, face plain | Modern, tight | Yes | CC0 | **The base for sliders** |
| [Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox) | They are files | Good; 115 people by artists, 10,000, 5,000, 2,500 and 500 triangles ([paper](https://www.frontiersin.org/journals/virtual-reality/articles/10.3389/frvir.2020.561558/full)) | Modern: suits, trades, medical | Yes, with 417 movements | MIT | **The best free people to import today.** No sliders; 4 GB repository |
| [Anny](https://github.com/naver/anny) | Yes | MakeHuman's body | None | Yes | Apache | A check for our sums |
| [CharMorph](https://github.com/Upliner/CharMorph) | In Blender; not tried | Not judged | Some | Yes | GPL; bodies CC0, CC-BY or AGPL ([docs](https://charmorph-docs.readthedocs.io), excerpt) | Nothing it adds; last commit on its main branch 2024, last release 2025 |
| [Blender Studio's base meshes](https://www.cgchannel.com/2023/06/download-blender-studios-free-human-base-meshes) | They are files | Very good, one from a scan ([notes](https://wiki.blender.org/release_notes/4.0/asset_bundles/), excerpt) | None | None found | CC0 | For sculptors |
| [Mixamo](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html) | No, a website | Mixed, dated | Fixed | Yes, many movements | Royalty-free | A person can import from it |
| [Human Generator](https://github.com/OliverJPost/HumGen3D) | In Blender; not tried | Not judged; pictures look good | Yes | Yes | GPL code; [68 to 128 USD](https://superhivemarket.com/products/humgen3d) with content (excerpt) | Paid |
| [MetaHuman](https://www.metahuman.com/en-US/license) | Not found | The best | Yes | Yes | Unreal's; "any engine" (excerpt) | A person can import from it. Needs Unreal |
| [SMPL-X](https://smpl-x.is.tue.mpg.de/modellicense.html) | Yes | Body from scans | None | Yes | Non-commercial | No |
| Ready Player Me | - | - | - | - | - | **Closed** in January 2026 after Netflix bought it ([TechCrunch](https://techcrunch.com/2025/12/19/netflix-acquires-gaming-avatar-maker-ready-player-me/)) |

Avatar Studio is a warning worth reading: it began with MakeHuman and [moved to Rocketbox](https://github.com/memoriesrohit/avatar-studio) for the people it shows. It gives no reason.

## 5. What Frictional does, and what Unreal gives

**Frictional has no maker of people.** Artists make each one, partly outside the house.

- SOMA: Art Bully Productions made "over 40 characters, creatures, robots" and most of their animations ([their page](https://artbullyproductions.artstation.com/projects/P4V98), excerpt). The files are Collada in the game's folder ([Polycount](https://forums.polycount.com/discussion/157959/soma), users).
- A user there says SOMA is "one of the few games where you can't get a good look at the character models". That is our art rule too.
- The Bunker: the same studio worked on it for the whole production ([their page](https://artbullyproductions.artstation.com/projects/EvDArA), excerpt). What it made beside the beast was not found.
- A fan page says all German soldiers of The Bunker are one model, seen only from afar ([Villains Wiki](https://villains.fandom.com/wiki/German_Army), excerpt, users). If true, distance was their way to many people from one.
- HPL2's tools take a finished model with a skeleton and add shapes for falling bodies ([wiki](https://oldwiki.frictionalgames.com/hpl2/tutorials/model_editor/tutorial_2)). No page on how HPL3 handles people was found.

**Unreal gives MetaHuman Creator,** inside the editor since 5.6: sliders for face and body, clothes that follow, and a build step in a cinema or a game quality ([Epic](https://dev.epicgames.com/documentation/metahuman/metahuman-creator-in-unreal-engine), excerpt). Its guide numbers start at 24,000 points for a head and 30,500 for a body and fall to 130 and 1,507 ([Epic](https://dev.epicgames.com/documentation/metahuman/platform-support-and-lod-specifications-for-metahumans), excerpt).

What to take: Unreal's **place** for it, a panel in the editor with the person in the real light. Frictional's **use** of people: few, half seen, posture before face.

## 6. Three ways

Work is counted in agent sessions, one task and its check each. They are my estimates and nothing measured stands behind them.

### Way 1, small: import and a good guide

**What a maker does**

1. Installs MakeHuman 2, or Blender with MPFB, or takes a person from Rocketbox.
2. Follows a page of ours: which body, which skeleton, how many triangles, how to pose, dirty and save as glb.
3. Puts the file into `assets/meshes` and drags it from the content browser into the level.

- **Work:** 2 sessions, one for the guide and one to try each step.
- **Risk:** low for us. For the maker it is an evening with a foreign program, which is the thing the feature should save. Hair turns into solid cards until cut-out works, and the skeleton is lost.
- **First evening:** take one Rocketbox person and one from MakeHuman 2 through the steps, and see what breaks.

### Way 2, middle: a person is a text file

The engine holds the packed body data and builds the person in Rust.

**What a maker does**

1. Writes or lets an agent write `people/widow.person.json`: sex, age 0.8, weight 0.3, height, a few face values, a skin, clothes by name, a pose by name, how dirty.
2. Runs one command, or places it in a level like any other thing.
3. Changes a number and sees another person. "Ten more like her" gives ten files from one with a seed.

- **Work:** 7 to 9 sessions. Readers and packed data 2; sums, checked point by point against MPFB, 1; clothes that follow and skin hidden below 1; poses 1; coarser meshes with fewer triangles in hands 1; dirt, tint and the agent's tool 1; Linux, limits and guide 1 to 2.
- **Wardrobe, extra:** 4 to 6 sessions for some eight loose garments (shirt, wide trousers, long coat, apron, gown, uniform jacket, boots, cap). This is art and needs Felipe's eye.
- **Risk:** middle. The sums are proven by others. The look is not.
- **First evening:** the test below.

### Way 3, large: the People panel

Way 2 with a window on it.

**What a maker does**

1. Opens People, presses "New person", or "Surprise me".
2. Moves sliders with numbers: age, weight, height, stoop, face. Body, clothes and bones follow while he drags, **in the light of his own level**.
3. Picks skin, hair, clothes, pose and dirt from small pictures, and drags the person into the room.
4. Later, when skeletons work on placed models, gives the same person a walk or a hunter's mind.

- **Work:** 7 to 9 sessions on top of way 2.
- **Risk:** middle to high. It shows every weakness of face and clothes at once, and it is one more panel to keep alive. It must not start before the text file is steady.
- **First evening:** none of its own. It stands on the test of way 2.

### The test of one evening

The question: **does a face and a garment from these data hold at 2 m in our flame?**

1. With the MPFB of `tools/miner`, make three people: an old woman, a heavy man, a thin young man. Free skins, free clothes, bare faces, no hood or cap.
2. Add one loose garment of ours, the miner's shirt, tied to the body the way MakeHuman ties clothes, on all three.
3. Draw them with `miner_shot` at 1, 2 and 4 m, from the front at eye height, in yellow and blue light, clean and dirty. Put one Rocketbox person beside them.
4. Felipe looks at one sheet.

| What he sees | Then |
| --- | --- |
| Faces hold at 2 m | Ways 2 and 3 as written |
| Faces hold only dirty, turned or from 4 m | Way 2, sold as people in the dark; dirt and hair over the face on by default |
| Faces fail | Way 1 with Rocketbox, and no maker |
| The shirt tears or sinks in on the heavy man | The wardrobe costs more; count again before starting |

## 7. Recommendation

**Do the evening test. If it passes, build way 2, then way 3 on top of it. Write the guide of way 1 as part of way 2, not as the feature.**

Why:

- **It serves the goal "make horror games fast".** People are where a maker without an artist stops. Way 1 sends him to another program; way 2 gives him a person in a minute.
- **It fits how Tickora works.** Levels, kinds, materials and items are small text files. A person as a text file can be written by an agent, compared in git and built again the same way.
- **Most of it is already written** under terms and in languages we can port from, Rust included.
- **It cuts our own work.** The miner took many rounds for one man. The next game needs others.
- **The panel alone would be the wrong start:** sliders on a file format that still changes get built twice.

**Before or after 1.0:** before, as two parts. The text file after 0.8.0 has cut-out materials, and the panel beside 0.19.0. It should delay neither the mine's looks nor the paid game. If 1.0 gets too full, the panel is the part to move out, not the text file.

### What people would show each other

For GitHub's stars the picture counts, not the feature list:

1. **A clip of ten seconds:** a face in candle light, somebody drags "age", and it grows old in the dark corridor where it stands.
2. **Eight lines of text beside the person they make,** then one number changed.
3. **"Surprise me", twenty times,** twenty strangers in one doorway.

What the numbers say, and no more than that:

- People do star makers of people: MPFB 952, Anny 711 in about a year, Humanizer 304.
- The technique alone does not draw them: Humentity does all of it in Rust and has 28. It has one still picture and needs a page of code to show a body.
- The mood would be ours. No free maker was found that shows its people in the dark, dirty and in old clothes.

## 8. Not known

- How a face looks at 2 m in our light. Nobody has looked.
- How far a garment made once can follow a bent body before it shows.
- How long the engine needs to build a person. Some dozens of lists of at most 19,158 points suggest milliseconds, but nothing was timed.
- Whether MakeHuman 2's changed body still fits the old clothes in all places. Its README calls it compatible but "no longer identical". We would stay with the old body.
- What Frictional's soldiers cost in triangles, and how HPL3 stores people.
- Whether MakeHuman 1.3.0 can save a person without a window.
- Which other games on Steam used MakeHuman. No list was found.

## 9. Questions for Felipe

| | Options |
| --- | --- |
| 1. The evening test | **Do it next, before any code (recommended),** because it can stop the whole feature for the price of one evening. / Wait until cut-out materials work, so that hair can be judged too |
| 2. If it passes | **The text file first, then the panel (recommended).** / Both at once. / Only a guide for import |
| 3. In 1.0? | **Text file in, panel in if time allows (recommended).** / Both after 1.0. / Both are a must for 1.0 |
