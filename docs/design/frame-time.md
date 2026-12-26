# Where the time of a frame goes

Can the new mine hold 33.3 ms at 1920x1080 on a GTX 1080? This page follows one frame through the renderer, says what to save first, what to measure, and what to cut if the measurements are bad. It serves step 4 of the production steps: "can we finish art this good, **and does it run?**"

**Read "After The Bunker's numbers" at the end first:** the tables below assumed one bulb with a shadow and walls of 8,000 triangles, and both have changed.

**Nothing here is a new measurement.** It is reading, counting and arithmetic. The renderer meant is the one on `overnight/surfaces`, which contains `overnight/detail` and has never been compiled. No GTX 1080 has run anything. The numbers are in `specs/mine/look/budget.json`; `python tools/look_budget/look_budget.py` adds them up, and `python tools/look_budget/frame_work.py` counts lamps, draws and shaded pixels over the map.

## Measured: the dense tunnel and the price of a triangle

Runs 2 and 3 of the list below, on an RTX 3060 at 1920x1080, release build, nothing else running. `gallery_cost` ran all 14 settings in 79 seconds; its first and thirteenth row are the same setting and differ by less than 2%. The picture was looked at first: closed, lit, no column missing. The last two columns are sums, card x 1.43 and processor x 1.25, not a measurement on a GTX 1080.

| Setting | Card ms | Surfaces ms | Processor ms | GTX 1080, card | GTX 1080, card and processor one after the other |
| --- | --- | --- | --- | --- | --- |
| Dense walls, 8 lamps, 2 shadow maps, 142,000 triangles in view | 7.3 | 5.9 | 2.3 | 10.4 | 13.3 |
| Near meshes all the way, 485,000 triangles in view | 8.6 | 7.1 | 2.3 | 12.2 | 15.1 |
| The same with a creature of 48,000 triangles, posed anew in each frame | 9.2 | 7.7 | 4.7 | 13.1 | 19.0 |
| The same, slowest 1% | 9.7 | | 5.6 | 13.9 | 20.9 |
| Walls of 2,000 triangles | 6.4 | 5.1 | 2.2 | 9.2 | 11.9 |

What one thing costs on the RTX 3060:

- **A lamp:** 0.4 ms over the whole picture (6 lamps, 2.45 ms). The dearest thing in the frame, so skipping lamps beyond their reach pays most.
- **Triangles:** about 1.1 ms for each million in view and in shadow, from 1 to 2 million. Walls of 8,000 against 2,000 cost 0.9 ms. The old row of 15.7 ms was wrong.
- **Draw calls:** 2.3 ms of processor for each 1,000 more meshes in view.
- **The creature:** 2.5 ms of processor and 0.6 ms of card, as the page guessed.
- **Two frames in the queue:** 10.0 to 7.4 ms, and 13.3 to 8.2 ms with the creature.
- **Pictures of 1024 in place of 2048:** no time, 192 MB less memory.

**What follows.** The dense look fits in 33.3 ms on a GTX 1080 by these sums even with one frame in the queue, with about 12 ms left in the slowest frames. Not in the tunnel: stains, relief, dust, more shadowed lamps, the game's own rules, and what the real mine has beyond walls, posts and stones. Surfaces of the usual view pass the limit of 7.0 ms; near meshes all the way are at 7.1. Two frames in the queue are a reserve now, not a condition. Still missing: run 1, today's mine with card and processor apart, and a real GTX 1080.

## Short answer

| GTX 1080 with a Core i7-6700K, ms | Card | Processor | One after the other | Both at once |
| --- | ---: | ---: | ---: | ---: |
| Usual frame, no creature | 8.5 to 15.0 | 2.4 to 6.1 | 10.9 to 21.1 | 8.5 to 15.0 |
| Slowest frame: heaviest view, creature under a lamp | 12.2 to 26.2 | 7.7 to 25.8 | **19.9 to 52.0** | **12.2 to 26.2** |
| Slowest, with the four savings below | 11.7 to 20.2 | 5.5 to 17.3 | 17.2 to 37.5 | 11.7 to 20.2 |

1. **The largest loss is waiting, not drawing.** The window asks for a queue of one frame, so processor and card take turns and their times add up. With a queue of two they work at the same time, and the slower one alone sets the pace. It is one number in the code.
2. **On the card, the pixels of the surfaces pass are the largest part,** 6 to 14 ms of the slowest frame. Triangles are not: 1 to 4 ms for all passes together.
3. **On the processor nobody had a budget.** Draw calls and the creature are the new parts.
4. **33.3 ms can probably hold,** if the queue is two. Without it, not safely.

## What the old sum got wrong

The old 32 to 43 ms was one list. It mixed two machines and two moments.

| Old row | What is wrong | Now |
| --- | --- | --- |
| The mine today, 13.7 | 9.6 ms of a **whole frame**, processor included, times the ratio of the **graphics cards**. In that run the card's own passes add up to 2.08 ms of the 5.5 ms median (`notes/base-progress.md`). A compiler was running too | Card 2.08 x 1.43. Processor: the rest x 1.25, the ratio of `physics.md` |
| One creature, 5.0 | 3.5 ms x 1.43, but measured on the old renderer, which moved every corner of the creature on the processor for each pass and each lamp. The new one does not. The 0.2 ms for posing was counted again in another row | Its triangles are in the triangle row, its posing in a processor row |
| Glass 1.5, cut-outs 0.5 | The limits of a **test room**: two panes over the whole view, a grate over the whole view. No page of the mine's plan names either | 0 to 0.5 together |
| New light formula 2.0 | Same: 32 lamps on every pixel. The mine sends 19 in its worst view | In the surfaces row |
| Denser walls, 6.4 to 22.5 for a million in view | Both ends come from two old rows, 4.5 and 15.7 ms. They drew the same triangles in the same passes from the same amount of memory, so the difference is not geometry; a card that had lowered its clock is my guess. Both also hold the pixels of the picture, which other rows count | 0.5 to 2.1 for each million **drawn**. 2.1 lays all 4.5 ms on 3 million triangles, times 1.43 |

The new span is wider than the old one, because the processor is now in it.

**The ratio 1.43 is the worst case for arithmetic.** In texture reads the GTX 1080 is ahead (277 against 199 a nanosecond), in memory it has 89%. In whole games sources disagree: [one test of ten](https://tech4gamers.com/rtx-3060-vs-gtx-1080/) has the RTX 3060 at 74 frames against 54, 1.37; [one benchmark](https://www.videocardbenchmark.net/compare/3502vs4966/GeForce-GTX-1080-vs-GeForce-RTX-3060-8GB) has the smaller 8 GB model level with the GTX 1080. So 1.43 is kept, and likely a little pessimistic.

## One frame, pass by pass

Counted over the map by the two scripts. "Slowest" is the heaviest view with a creature under the nearest lamp.

| | Median view | 95 of 100 | Most |
| --- | ---: | ---: | ---: |
| Lit lamps in the pixel loop, 9 at most | 2 | 6 | 8 |
| Of those, how many reach a pixel | 0.6 | 1.3 | 2.0 |
| Pixels shaded for one seen, walls, floor and roof only | 1.33 | 1.64 | 1.71 |
| Draws for one pass, nothing shared | 162 | 354 | 503 |
| The same, when equal pieces are drawn together | 104 | 229 | 327 |

| Pass, in order | What it handles | Usual, ms | Slowest, ms | How sure |
| --- | --- | ---: | ---: | --- |
| 1. Shadow map of the lantern, 512 wide | Nearly the whole view again: 0.25 to 0.45 million triangles, and the creature. Drawn again whenever the player moves | 0.1 to 0.5 | 0.2 to 1.0 | Triangles counted, rate guessed |
| 2. Shadow map of the nearest lamp, 256 wide | 0.24 to 0.42 million, **only** when a creature moves in its reach, the nearest lamp changes, or a piece in it changes its level of detail | 0 | 0.2 to 1.0 | Same |
| 3. Contact shadows: first drawing of everything | All triangles in view | 0.1 to 0.5 | 0.3 to 1.2 | Same |
| Then half size, samples, blur, back to full size | Every pixel once | 0.75 | 0.75 to 0.9 | Measured x 1.43 |
| 4. Surfaces: second drawing of everything | All triangles in view | 0.1 to 0.5 | 0.3 to 1.2 | As 1 |
| Its pixels | Every pixel 1.3 to 2.5 times, each with up to 10 round lamps and 9 spots | **4.3 to 7.6** | **6.4 to 14.0** | **Weak** |
| 5. Stains | One and a half thin layers | 0.5 to 1.0 | 1.0 to 1.7 | Guess |
| 6. Relief, inside the surfaces pass | Pixels within 6 m | 1.0 to 1.5 | 1.0 to 1.5 | Guess, weak |
| 7. Fog and haze | Every pixel once, haze for each lamp | 0.3 | 0.5 to 1.0 | Usual measured |
| 8. Dust, falls, drops | Thin layers | 0.5 to 1.5 | 0.8 to 1.5 | Guess |
| Glass and cut-outs | Not planned in the mine | 0 | 0 to 0.5 | Guess |
| 9. Bloom, grading, smooth edges, text | Every pixel, a few times | 0.7 | 0.7 to 0.8 | A third measured |
| **Card** | | **8.5 to 15.0** | **12.2 to 26.2** | |
| Rules, scene, culling, lists | Once a frame | 2.0 to 4.3 | 3.5 to 9.4 | Whole frames measured, share taken by subtraction |
| Draw calls | 3 or 4 passes: 310 to 490 usual, 1,300 to 2,000 slowest | 0.4 to 1.8 | 1.6 to 7.5 | Calls counted with guessed materials, 1 to 3 microseconds each guessed |
| Posing and packing a creature of 48,000 | A new mesh in each frame | 0 | 2.6 to 3.9 | Posing scaled from 0.2 ms for 5,960; packing guessed |
| Meshes seen for the first time | See the fault below | 0 | 0 to 5 | Guess |
| **Processor** | | **2.4 to 6.1** | **7.7 to 25.8** | |

**Drawn more than once:** everything in view three times (lantern, contact shadows, surfaces), a creature under a lamp four times. The 2.1 million triangles of the slowest frame are drawn from 0.55 million in view.

**The guess that matters most** is the price of the surfaces pass's pixels: 7.6 ms between its ends, more than any other card row. It is a product of two weak numbers:

- **One full layer,** 4.0 to 5.6 ms: today's pass (1.15 x 1.43 = 1.65, and up to 2.5 in a heavy view), the new light formula (1.2 to 2.0), bounced light (0.7), glow and reflections (0.4).
- **How often a pixel is shaded,** 1.6 to 2.5. A card shades blocks of 2 by 2 pixels, so small triangles pay for pixels outside them: 4 times for a triangle of half a pixel, 2 times at 8 pixels, 1.4 at 50. The script gives 1.71 for the worst view of bare tunnel; props are finer. On top come layers that are painted and then covered.

So **the density of the meshes costs pixels first and triangles second.** A wall of 8,000 triangles is fine at 3 m and wasteful at 8 m.

**A fault found while reading.** Loading draws the scene once so that every mesh is ready. But a mesh is kept on the card only after it was asked for in three pictures in a row (`SETTLED_FRAMES` is 2 in `renderer/geometry.rs`), and one that is not kept is forgotten after the picture. So each mesh is packed and sent when the player first sees it. That fits the single frames of 20 to 65 ms that `publisher-audit-craft.md` saw on a busy computer, and dense meshes make it worse.

## What to save first

None of these needs a feature the GTX 1080 or wgpu's downlevel defaults lack.

| | Saving | Usual, ms | Slowest, ms | From | Work | Risk for the picture |
| --- | --- | ---: | ---: | --- | --- | --- |
| **1** | **A queue of two frames.** `desired_maximum_frame_latency` from 1 to 2 in `renderer/window.rs` | 2.4 to 6.1 | **7.7 to 25.8** | wgpu: at 1, processor and card cannot work in parallel ([docs](https://docs.rs/wgpu/latest/wgpu/type.SurfaceConfiguration.html)). [Microsoft](https://learn.microsoft.com/en-us/windows/uwp/gaming/reduce-latency-with-dxgi-1-3-swap-chains) names our case: each fits, the sum does not, use 2. Amnesia 1 flushes and goes on; its call that waits is [commented out](https://raw.githubusercontent.com/FrictionalGames/AmnesiaTheDarkDescent/master/HPL2/core/sources/engine/Engine.cpp) | One number | None. **The mouse answers later,** by about one frame |
| **2** | **Keep the depth of the contact shadow pass.** Surfaces then draw only what is really seen | 0 to 2.4 | 0 to 4.5 | Covered layers, guessed at up to 1.5 times. DOOM lights only where the depth is [equal](https://www.adriancourreges.com/blog/2016/09/09/doom-2016-graphics-study/). HPL2 draws depth first as well | Small | Of two surfaces at one depth, the other may win. Goldens decide |
| **3** | **Skip a lamp beyond its reach,** and one behind the surface | 0.1 to 0.3 | 0.5 to 1.5 | In the slowest view 12 of 19 lights add nothing to a pixel, yet are worked out in full, shadow and highlight included. HPL2 draws each lamp only inside its own shape | Two lines in each loop | None: what is skipped is zero. The second half holds only for materials with the new light formula; the old highlight shines past the edge |
| **4** | **Settle every mesh while loading:** draw the loading picture three times | 0 | 0 to 5 | The fault above | A few lines; the simpler meshes must be in the stock too | None |
| **5** | **Pose creatures on the card** | 0 | 2.2 to 3.5, processor | HPL2 poses [on the processor](https://raw.githubusercontent.com/FrictionalGames/AmnesiaTheDarkDescent/master/HPL2/core/sources/scene/SubMeshEntity.cpp), and sends only places, normals and tangents. Ours also packs UVs and indices again | Middle: bones in a uniform, two more vertex attributes, 15 of 16 used, in three passes | Small. Culling needs a box around the pose |
| 6 | Finer meshes nearer: to 6 and 14 m in place of 8 and 18 | 0.2 to 0.4 | 0.7 to 1.7 | Counted: 1.71 falls to 1.56 and the view loses 15% | One line of data | Pops may show; judge while walking |
| 7 | The lantern's shadow from the next simpler mesh | 0.1 to 0.4 | 0.2 to 0.8 | Three quarters of its triangles | Small | A mesh that shades itself wrongly: dark spots, light at edges |
| 8 | A kept map for what stands still, creature drawn over a copy | 0 | 0.2 to 0.9 | DOOM does it, page above. Only with a creature under a lamp | Middle | None |

Savings 2 to 5 are in the last row of "Short answer". Number 1 is its last column.

Details for whoever builds 2: every solid is drawn today by a shader that contains `discard`, and with depth writes that can take away the early test ([Pettineo](https://therealmjp.github.io/posts/to-earlyz-or-not-to-earlyz)). With depth kept, solids test "greater or equal", write no depth, and the early test is whole. Both vertex shaders need `@invariant` on their position. Cut-outs are not in the first drawing, so they keep their own pipeline. Without contact shadows nothing changes.

**Looked at and left out:**

| Idea | Why not |
| --- | --- |
| Smaller shadow maps with distance | HPL2 does it: 1024 to 128, one step down at 10 m, another at 20, none past 40. Ours are 512 and 256 already; their pixels cost next to nothing, their triangles do |
| Keeping maps of lamps that stand still | Written already. HPL2 does the same (`ShadowMapNeedsUpdate`), and HPL3 tells makers to switch ["shadow affects dynamic"](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Indoor_Level_Performance) off |
| Culling by gallery, questions to the card about what is hidden | The mine already sends only tiles in sight, 7 at the median and 22 at most. HPL2 asks the card because its rooms are free shapes. For levels from the editor, not here |
| Lists of lamps for parts of the picture | At most 9 lamps. Skipping does the same without new code on the processor |
| Light as in HPL3, in a pass of its own | Frictional gave no times, only that cost becomes objects plus lamps. We light all lamps in one draw, so that gain does not exist here |
| Recorded bundles of draws | wgpu [replays them one by one](https://docs.rs/wgpu-core/25.0.0/src/wgpu_core/command/bundle.rs.html) |
| Mesh shaders, shading at a lower rate | The GTX 1080 has neither |

I found **no published time of a single pass on a GTX 1080** that compares with ours, in about ten searches. For scale only: DOOM drew a frame with 1,331 draw calls in under 16 ms on a GTX 980 (page above), and most lists give The Bunker's least card as a [GTX 460](https://www.systemrequirementslab.com/requirements/amnesia-the-bunker/22130).

## What to measure, in this order

On a quiet computer, 1920x1080, release build. Each run lasts about a minute. Beside each one, `nvidia-smi --query-gpu=pstate,clocks.gr --format=csv -l 1`: a card that is not busy lowers its clock and looks slower than it is. Write down card and processor **apart**; a headless run always lets them take turns, so its total is not the game's.

| | What it settles | Scene and command | What follows |
| --- | --- | --- | --- |
| **1** | Processor against card in today's mine: 5.9 ms of doubt. Also that the unbuilt renderer works | `coal-mine --headless --measure 60 --windowed-size 1920x1080 --replay PATH`, any saved session that walks to the creature. Then `creature_cost 300`. No code to write. The recording used before is not in the repository | Phases `advance` to `submit` x 1.25 replace the processor row; `gpu_` lines x 1.43 the card's. If the processor is over 7 ms at the 99th percentile, look there before touching the picture |
| **2** | The price of a shaded pixel: 7.6 ms of doubt. Also draw calls: 5.9 ms | **To write:** `crates/tickora-render/examples/gallery_cost.rs`, about 250 lines from `detail_cost.rs`. 36 m of tunnel, walls, roof and floor as bumpy grids of the planned triangles, three posts and caps a tile, eight small things a tile, noise pictures of 2048 with roughness, lantern and 8 lamps with their glow. Choices: near triangles 8,000, 4,000, 2,000; lamps 2 and 8; 500 and 2,000 draws of the same triangles | `surfaces` x 1.43 against 6.4 to 14.0. At or under 10: art as planned. Over 10: savings 2 and 3 first, then walls of 4,000. The gap between 500 and 2,000 draws gives the price of one |
| **3** | The price of a triangle, and which of 4.5 and 15.7 was true | `detail_cost 300 10 120 walk`, then `1000 10` and `2000 10`. No code to write | The slope of `shadows` over the triangles is the rate. Under 1 ms a million on our card: leave triangles alone. Over 1.5: saving 7 and shorter distances |
| 4 | Savings 2 and 3 | Run 2 again after building them | Kept only if they save what they cost in code. Goldens must hold |
| 5 | The large creature | `creature_cost 300` with the near mesh of `overnight/monsters`, or the present one cut finer in the test | Over 3 ms on the Ryzen: saving 5. Under: leave it |
| 6 | The queue of two | The game in its window with `--measure 60`, one frame against two. **It takes the screen: ask Felipe first** | Total falls from the sum towards the larger part. He also says whether the mouse feels late |
| 7 | Relief, stains, dust | Each as an option of `gallery_cost`, as steps D1, A1 and E1 of `bunker-air.md` are built | Over its limit: the order of cuts below |
| 8 | The ratio 1.43 | Runs 1 and 2 with our card held at 1,240 MHz, `nvidia-smi -lgc 1240`, then `-rgc`. That is the GTX 1080's arithmetic. Not sure that Windows allows it on this card; needs an administrator, so Felipe | A number for the worst case without the card |
| 9 | The truth | The same programs in a zip on a real GTX 1080, as `surfaces.md` plans | Replaces everything above |

**Before art is made in number, runs 1 to 3 are enough.** They need no art. Only run 2 needs a program, and all three wait for the first build of `overnight/surfaces`. The target corner can be made meanwhile: a wall made with 8,000 triangles gives one of 4,000 by a script, so nothing is thrown away. What must wait is the count of materials on a wall, since four pictures on one wall are four draws in each of two passes.

## If it is still too slow

After savings 1 to 5, in this order. The card's and the processor's cuts do not replace each other: cut where the longer time is.

| Card | Saves in the slowest frame, ms |
| --- | ---: |
| Relief off | 1.0 to 1.5 |
| Meshes to 6 and 14 m, walls near by from 8,000 to 4,000 | 1 to 3 |
| Dust at half size | 0.4 to 1.1 |
| Surfaces at 1600x900, sharpened up, as a setting | 2 to 4 |
| Never: stains, bounced light, grading. They carry the look | |

| Processor (the first two are guesses) | Saves, ms |
| --- | ---: |
| One picture for a wall in place of up to four | 0.5 to 2 |
| Small things of one tile joined into one mesh | 0.5 to 2 |
| Creature from 48,000 to 25,000, or posed in every second frame beyond 8 m | 1.2 to 1.9 |

## Read as somebody who wants to refute it

| Attack | Answer |
| --- | --- |
| "Both at once is a trick. The slower part still counts" | Yes, and it is in the table: the processor can reach 25.8 and the card 26.2. Both are under 33.3 |
| "You halved the problem by naming a new column" | The old sum already assumed turns, without saying so, because the code takes turns. The setting is real and documented. Whether our game gains the full overlap is run 6 |
| "26.2 is your worst case. Why should it be the worst?" | It is not a bound. Each end is a guess for one row. What could break it: a light formula dearer than 2.0, props much finer than walls, or haze of eight lamps |
| "All worst cases together never happen" | True, so 52 and 26 are too dark. I kept them because no whole frame can say how much |
| "Relief should be multiplied by shaded pixels too" | It should. At 2.5 times it could reach 3 ms. It is the first to go |
| "Your draw calls rest on eight things a tile and four pictures a wall" | Both are guesses from the plan's text. Hence run 2 counts time for each call, not for the mine |
| "The processor share comes from subtracting two numbers of a busy computer" | Yes. The quiet runs give 2.0 and 3.5, the busy one 4.3 and 9.4; both ends are in the row |
| "With vertical sync, 20 ms becomes 33 on a 60 Hz screen" | Right, and 33.3 is the goal. But 34 becomes 50, so stay under 30 |
| "The dream and the yard are not in the map you counted" | Correct. They were as heavy as a gallery before (`creatures.md`), and need the same counting |
| "One number costs nothing, so why was it 1?" | For the mouse. In a game where a creature hunts you, that matters, so it is Felipe's choice |

**How sure:** that waiting and shaded pixels are the two largest parts, fairly sure, since the first is documented and the second leads at both ends. That the slowest frame stays under 33.3 with savings 1 to 5: likely, about four in five by my own judgement. That it stays under without a queue of two: about even.

## After The Bunker's numbers

`docs/research/bunker-study.md` counted 43 spots with shadows in one wing of the game, where this page assumed the lantern and one bulb. And [bunker-look-order.md](bunker-look-order.md) takes walls of 2,000 triangles in one material of three layers, where this page assumed 8,000 in up to four pictures. **This section is the one place for the shadows of many lamps and for what both changes do to the time.** It is arithmetic by hand on the rows above; `look_budget.py` and `frame_work.py` have not been run since, and nothing is measured.

### How many shadows the mine needs

| | The game, one wing | The mine |
| --- | --- | --- |
| Lamps | 74 spots, 43 with a shadow: 28 low, 6 middle, 9 high | 22 bulbs on 161 tiles, the nearest pair 8.5 m apart, and the lantern |
| Shadow ends | 18 m from the eye, fading | The same: 18 m, fading from 14 m, so none pops |
| In one frame | Not read; the program decides | **The lantern and at most 5 bulbs.** Counted by hand on `layout.txt`: 5 bulbs lie within 18 m of the eye at the densest place (row 8, column 14), 3 or 4 of them in sight. `frame_work.py` must count it for every tile |
| Size | Low, middle, high; sizes not read | Bulbs 256, lantern open 512, lantern shut 1,024 |
| Kept or drawn again | A lamp not needed for play is drawn once and kept; in this wing all shadowed lamps were set to see moving things | **Bulbs are kept.** A bulb's map is drawn again only when a creature or a moved thing is inside its 500 cm. The lantern's is drawn in every frame in which the player moves |

Three things have to change in the code for that, all small:

1. `MAX_SHADOW_SPOTS` from 4 to 6, and `SHADOWED_LAMPS` in the mine from 1 to "every bulb within 1,800 cm, the nearest 5".
2. A shadow that fades with distance from the eye, one number for each spot, as the game has it.
3. **A kept map is drawn from one fixed level of each mesh,** the middle one. Today a map is drawn again when a piece in its reach changes its level of detail, which with five kept maps would happen at every few steps. It is saving 7, for another reason.

Lamps of other kinds stay inside the limits of a scene: with fill and housing light, a bulb is one spot and two round lights, so five bulbs and the lantern are 6 of 16 spots and 11 of 16 round lights. Fog boxes do not: five lit bulbs, the dark plugs and the dust of a fall can pass `MAX_FOG_AREAS` of 8, so the mine sends the nearest 8, or the limit goes to 16. That is counted in step 7 of the order.

### What it does to the slowest frame

Card, in ms, slowest frame, before the savings:

| Row | Was | Now | Why | Kind |
| --- | ---: | ---: | --- | --- |
| Triangles, all passes | 1.0 to 4.0 | 0.6 to 2.4 | Walls, roof and floor of a near tile fall from 30,000 to 7,500, a near tile with its things to about six tenths | Counted from the table of triangles; the rate is the old guess |
| Surfaces, their pixels | 6.4 to 14.0 | 5.6 to 11.2 | Coarser triangles: a pixel is shaded 1.4 to 2.0 times in place of 1.6 to 2.5 | Guess |
| Three layers on walls, roof and floor | 0 | 0.5 to 1.2 | Six more picture reads on most pixels | Guess, weak |
| Shadow taps of up to 5 bulbs | in the row above for one | 0.2 to 0.6 | Four taps for each bulb that reaches the pixel; at most two reach one pixel, since bulbs are 8.5 m apart and reach 5 m | Guess |
| Bulb maps drawn again | 0.2 to 1.0 | 0.2 to 1.2 | A creature can stand in the reach of two bulbs at once; each map is 256 wide over fewer triangles | Guess |
| Glow sprites, fog boxes in place of marched haze, dust at lamps in place of the box round the eye | 1.3 to 2.5 | 1.3 to 2.6 | About 340 specks and 20 soft clouds in sight where 3,000 motes were planned; the clouds are the cost | Guess |
| Stains | 1.0 to 1.7 | 1.0 to 1.7 | Fewer triangles under each, but most now cover and are lit again | Guess |
| **Card, slowest** | **12.2 to 26.2** | **11.7 to 23.9** | | |
| **Processor, slowest** | **7.7 to 25.8** | **7.2 to 23.8** | One material for a wall in place of up to four pictures: 0.5 to 2 ms of draw calls | Guess |

**So the time still holds as it held before, and for the same reason:** each part is under 33.3 ms, the two in turn are not, and a queue of two frames is what makes it fit. Many shadows cost little here because bulbs are far apart and their maps are kept; they would cost much in a level with lamps every 3 m, which the mine is not. The denser walls were the larger risk, and they are gone.

- **Run 2,** `gallery_cost`, gets other choices: near triangles 2,000, 4,000 and 8,000; one layer and three; one shadowed spot and six.
- **"What to save first" stays,** in its order. Saving 8, a kept map with the creature drawn over a copy, now serves five maps and moves up beside 7.
- **If Felipe keeps the dense walls,** the first two rows of the table go back to "Was", and the card's high end is about 28.
