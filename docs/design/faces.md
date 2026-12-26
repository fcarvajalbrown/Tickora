# Faces: do free data give people or dolls?

A trial of four faces from MakeHuman's free data, drawn by the engine in the crushed gallery of the coal mine. The question was asked by ADR 0023: if they look like dolls at 1 and 2 m, no maker of people is built.

- **The step:** a character at step 4 of `game-production-steps`, judged in the game's own light.
- **Who judged:** the maker of the pictures alone, from still pictures. No other person has looked, and nothing moved.
- **Where:** `tools/people` makes them, the example `people_shot` of `tickora-mine` draws them. Models and pictures are in `work/people`, outside git.
- The four are invented and portray no real person.

## Answer

**In this light they are people, not dolls, with one weak head: the boy's.** At 4 and 2 m all four hold. At 1 m the three old faces hold and the boy reads as a figure from a game, because of his hair.

| | 1 m, yellow | 1 m, blue | 2 m | 4 m | Turning | Lit from below | What a stranger says first (a guess) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Worn man, 40, cap | Person | Person | Person | Person | Person | Person, the strongest picture | "A tired miner" |
| Heavy man, 50, moustache | Person | Person | Person | Person | Person; the moustache is a brush from the side | Person | "An angry foreman" |
| Old woman, scarf | Person | Person, eyes a little glassy | Person | Person | Person; the scarf is too smooth | Person | "A stern grandmother"; some will say an old man |
| Boy, 16 | Between: good face, hair like a helmet | Between | Person | Person | The hair gives him away | Between | "A character from a game" |

- **Best: the worn man.** Deep folds, coal in the folds, a cap that hides the hair and shades the eyes.
- **Worst: the boy.** A smooth young face has nothing to hold on to, and his hair is a shell with a hard edge.
- **The rule that follows:** age, dirt and headwear carry these data. Young, clean and bareheaded is where they fail.
- **Fright:** the boy's second look has wide eyes, raised inner brows and a pulled mouth. At 1 m it reads as fear or worry; at 2 m only the eyes read.
- **The crooked nose is too weak.** The data's lopsided sliders push it as far as 2.4 times their normal end, and from the front it still reads as a broad nose, not a broken one.

Sheets: `work/people/sheets/faces.png` (all four, the one to look at), `turning.png`, `close.png`, `beside.png`.

## Beside them

| | What it shows |
| --- | --- |
| The miner of `tools/miner` | No face: the cap and the turned head hide it. The new heads are clearly better at 1 m, and his way of hiding is still the cheaper one from 4 m |
| The Stooper | Drawn here with plain skin in place of its own wet one. It has no eyes and reads by its mouth and outline. A human face beside it makes it stranger |
| SOMA | Not looked at in motion or in pictures here. A user on Polycount says it is "one of the few games where you can't get a good look at the character models" (`docs/research/people-maker.md`) |
| The Bunker | A fan page says all German soldiers are one model with a plain face and a thick moustache, hard to see because they stay far away ([Villains Wiki](https://villains.fandom.com/wiki/German_Army)). Not checked in the game |

So the reference games mostly avoid the question that these four faces answer.

## How they are made

1. **A text file for each person,** `tools/people/people/NAME.person.json`, about 40 lines: sex, age, weight, ancestry, face sliders by the data's own names with a sign, skin, brows, eyes, hair, what is worn, dirt, stance, and looks made of the data's own expressions.
2. **The head** keeps the data's own surface: 6,232 triangles, no change by hand.
3. **The eyes are ours:** a ball with a raised cornea, a dark iris, a white that is grey-yellow and red at the corners, darkened under the lids, and nearly mirror smooth so that the lamp shows in it.
4. **The skin** starts from a free skin of 2048, of which the head uses about a quarter, and is painted anew at 2048 for the head alone: redness, blotches, brows, tired eyes, folds, cracked lips, stubble, pores, coal and sweat. Every mark is placed by the bones and eyes of the face, so it follows any face. Colour, relief and shine are three pictures.
5. **The body** is the miner's: shirt, trousers, sash and neck cloth hung by cloth simulation, or a skirt and a shawl. Its skin ends exactly where the head's begins.

`bash tools/people/all.sh body,head,skin` makes all four. A body takes about two minutes, a head half a minute, a skin at full size one to two minutes.

| Triangles | Boy | Worn man | Old woman | Heavy man |
| --- | --- | --- | --- | --- |
| Head near, all pieces | 9,337 | 9,022 | 10,556 | 9,712 |
| Body near | 9,000 | 9,000 | 9,000 | 9,000 |

The old woman is over the 10,000 meant, by her scarf. Coarser heads aim at 2,200 and 500, bodies have 3,000 and 900; at 4 m the coarse worn man looks like the fine one. **Frame time was not measured.**

## See-through hair works already

The plan said hair with holes does not exist yet, and `docs/design/own-files.md` says the same. **On this branch the renderer draws it:** a material with `cut_out` drops the empty parts of a picture (`crates/tickora-render/src/renderer.rs`). The boy's hair, the grey hair of the old woman and the lashes use it. Roughness for each point works too, which is what makes eyes, sweat and coal differ.

| | Today | What is missing |
| --- | --- | --- |
| Hair | Holes with hard edges | Soft edges. A hard hairline is what says doll first |
| Lashes | Upper lid only; the lower ones turned into black dots | Softness, or more points for each pixel |
| Brows | Painted into the skin with a little relief | Hairs that stand off; seen only at 1 m |
| Shadow of hair | Falls as if the cards were solid | Holes in shadows |

`people_shot --no-cards` draws them without anything that has holes.

## The rounds

Seven rounds were looked at and mended before the last one.

| Round | What said doll | Mended by |
| --- | --- | --- |
| 1 | Glowing orange iris, lower lashes as dots, brows like stickers, chin in the neck cloth | Dark iris, upper lashes only, painted brows, lower cloth |
| 2 | Eyes like an animal's, coal like camouflage, forehead lines like a map | Smaller iris, softer coal in finer grain, broken lines |
| 3 | Black cap, white glint over the whole iris, body showing through the chin | Cap turned right side out, eyes round again, neck cut lower |
| 4 | Scribbles of hair on the forehead, white eye corners, open neck behind | No tufts at the fringe, duller white, darker under the lids |
| 5 | Gap below the ear, scarf like a ring, a grey patch at the temple | Scarf laid on the hair, temple hair painted |
| 6 | Only the comparison with the Stooper | Posed and turned to the eye |
| 7 | A dark hole in the side of the neck, an ear through the scarf | Body and head split along the data's own edge, scarf brought forward |

## What is still weak

- The boy's hair, as above.
- Edges are jagged: the renderer has one sample for each pixel. Eyes suffer most, about 25 pixels wide at 1 m and 12 at 2 m on a screen of 1920.
- Skin lets no light through. Ears and nose are painted red to hide it, which will not hold against a lamp behind the head.
- The shadow of hair and peak is a hard patch on the forehead.
- Nothing moves. A still eye forgives; one that never blinks does not. Blinking, a turning gaze and breath are untried.
- One light and one place. Daylight at the surface was not tried and will be harder.

## Going on

**Recommended: go on with way 2 of `people-maker.md`, with old, dirty and covered heads as what it does well, and show it to a few people first.** Why: the one risk that page named was the look at 2 m, and it holds there for all four.

| Next | Agent sessions, an estimate |
| --- | --- |
| Show the sheet to three to five people for one second each and write down their first word | None; it needs people |
| Hair with soft edges and several samples for each pixel | 2 to 3, in the renderer, with its frame time measured |
| Blink and gaze for a still head | 1 to 2 |
| Way 2 itself: reader in Rust, sums, clothes, dirt | 7 to 9, as counted before, and 1 to 2 for the skin painter in Rust |
| Wardrobe | 4 to 6, as counted before |

## Open choices

Taken here so that work could go on; each is Felipe's.

| Choice | Taken | Others | To undo |
| --- | --- | --- | --- |
| Hair with holes, though the plan asked for solid hair | Used, because it works and is nearer to a person | Solid only | Leave `hair.from` and `lashes` empty in the text file |
| Names in the text file | The data's own slider names | Our own short words, such as "nose: crooked" | Change `slider_files` in `people.py` |
| Eyes | Our own ball and painting | The data's eyes | `eyeball` in `people.py`, `paint_eye` in `skin.py` |
| Where the four files live | `tools/people/people` | `specs/people` | Move them, one path in `build.sh` |
| The miner's straight neck cloth and shirt for the men | Reused | Clothes for each | The wardrobe |

## Credits

| Part | Source | Terms |
| --- | --- | --- |
| Body, sliders, expressions, skeleton | MPFB 2.0.18, <https://extensions.blender.org/add-ons/mpfb/> | Data CC0; the program is only run |
| Skins `young_asian_male`, `old_caucasian_male`, `old_asian_female`, `middleage_caucasian_male`; hair `short02`, `short04`, `ponytail01`; brows; lashes | MakeHuman system assets, <https://static.makehumancommunity.org> | CC0 |
| Weave of cap and scarf | Poly Haven `rough_linen`, <https://polyhaven.com/a/rough_linen> | CC0 |
| Clothes | `tools/miner` | Ours |
| Eyes, coal, sweat, stubble, folds, lips, scarf, moustache | `tools/people` | Ours |
