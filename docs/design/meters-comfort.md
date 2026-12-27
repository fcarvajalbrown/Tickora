# Meters that show, less head movement, colour-blind modes, and a crash folder

Four parts of version 1.0. The rules of a meter are in [remembering.md](remembering.md) and [levels.md](levels.md); this page is about what the player sees and hears of it, and about three things that help him or the maker.

## A meter that shows

The `shows` list of a meter file changes the picture and the sound. Each entry grows from nothing at `from` to its `strength` (0 to 100) at `to`. `from` may be the larger number: air darkens the edges from 40 down to 0.

| `effect` | What changes |
| --- | --- |
| `dark_edges` | The corners go dark: `Post::vignette` |
| `grain` | Noise like film, stronger in light than in black: `Post::grain` |
| `less_colour` | The picture goes towards grey: `Post::saturation` |
| `sound` | `file` plays in a loop at the ears, as loud as the entry is strong |

- When two entries have the same effect, the stronger one counts. The look a level has already is never made weaker.
- What is shown follows the meter: a twentieth of what is missing in each tick. A bandage that gives 60 at once changes the picture over about a second.
- The sound is an emitter in the world of the game. It is saved, replayed and in the hash. It stops when the game ends.
- `on_screen` draws a thin bar without a word at the top left: `never` (the default), `when_it_moves` (for a second and a half after it moved, then it fades) or `always`.
- The code is `tickora_app::meters`: `ShownMeters` is a component of the player, `felt` gives the effects, `show` follows the meters and starts and stops the sounds, `draw` the bars. The starter uses it in `look.rs`, `cellar.rs` and `game.rs`. A game with no file in `meters/` has no such component, so its hashes stay.
- A level whose map is made of letters does not move meters, as before.

The sample is `templates/starter/samples/fear`, a dark room with one meter. From the folder of the game: `cargo run --release -- --project samples/fear`, then F puts the lamp out.

## Less head movement

*Head movement* in Settings goes from 0 to 10 and shows its number. It is kept as `head_bob`, the name the coal mine saved already. It scales:

- the sway of walking and running: down with each footfall, and to the side of the foot (`tickora_app::head::Head`);
- the shake when the player is caught (`tickora_app::head::Shake`), and in the coal mine the shake of a roof that cracks or falls;
- the lean of the view when the player is caught.

At 0 the camera follows the player's own path. Two things stay at 0, because they show what happened and are not decoration: the view turns to the creature, and it sinks to the floor. Only the picture moves. The rules, the hash and what the player can reach are the same at every number.

## Colour-blind modes

*Colour-blind mode* in Settings is off, protanopia, deuteranopia or tritanopia. It is the last step of the picture, before menus and text are drawn over it:

1. The picture is turned into light, with the gamma of a screen, 2.2.
2. What the player cannot see is what is left between the colour and the colour as he sees it. The tables for that are those of Machado, Oliveira and Fernandes (2009) at full strength.
3. That part is moved to colours he does see: from red to green and blue for the first two, with the numbers 0.7 and 1 that daltonization programs use since Fidaner, Lin and Ozguven (2005), and from blue to red and green for the third, with the same numbers.

All three become one table of nine numbers, `ColourBlind::rows`.

**What it helps with:** two things that differ only in colour, such as a red and a green lamp, a wire, or a stain of blood on brown wood.

**What it does not help with:** finding the creature. In a dark game that is a matter of brightness, and this step leaves black, grey and white exactly as they are. *Brightness*, and light in the level, are for that. It makes a pure red lighter, which can make a red lamp easier to see, and a very strong colour can run into the end of the range and lose some of its shape. It is made for people who lack one kind of cone; who sees it only weaker may find it too strong. **A level should never need colour alone:** give the two lamps another place, shape or rhythm too.

The menus of the coal mine do not offer it yet.

## A crash folder

A game that stops by a fault leaves one new folder in `crashes/` of its data folder, named with the second it happened:

| File | What it holds |
| --- | --- |
| `log.txt` | The log of the run, and the fault |
| `computer.txt` | Game, engine, graphics card, driver, system, processor, memory |
| `session.tkil`, `session.txt` | The inputs so far. `--replay` plays them up to the fault |

- Nothing is sent. The message on the screen names the folder, and the player decides.
- No path in it holds the name of the user: `C:\Users\Ana\x` is written `C:\Users\~\x`. The session holds keys and turns, no text.
- It is also made when the game cannot start its graphics.
- A fault inside the driver that ends the program at once, or a computer that switches itself off, leaves no folder. The session is on the disk all the same, up to ten seconds old, in `sessions/`.

## A limit on frame time

```
starter-game --headless --measure 20 --limit 33.3
```

ends with an error when the slowest 1% of the frames take longer than 33.3 ms, that is, when `p99_ms` of the report is above it. It works with a window and with `--replay` too. A run on a build machine without a graphics card measures its processor, so take a limit from the computer you mean.

## What Frictional does

Read in the public source of Amnesia: The Dark Descent.

| Where | What it does | What was taken |
| --- | --- | --- |
| `cLuxPlayerSanity::UpdateInsanityVisuals`, `LuxPlayerHelpers.cpp` | Below a limit, the lower the sanity the stronger the effect, and the strength moves towards its goal by one a second | An effect that grows between two numbers and is followed smoothly |
| `UpdateLosingSanity`, same file | A heartbeat, louder and more often the lower the sanity | A sound that follows. Ours changes only how loud it is |
| No bar for sanity or health while playing | The inventory shows both | `on_screen` is `never` |
| `cLuxMoveState_Normal::UpdateHeadBob`, `LuxMoveState_Normal.cpp` | Down and to the side in a wave tied to the steps, farther when running, grown and faded in 10 cm a second; the step sounds at the lowest point | The same shape and the same fading. The sizes are ours, because the game's are not in the source |
| `cLuxEffect_ShakeScreen`, `LuxEffectHandler.cpp` | A shake that grows, holds and fades | The same three times. Ours swings in waves, not by chance, so a picture can be drawn again |
| `LuxMainMenu_Options.cpp` | No setting for head movement and none for colour blindness | Both are ours. The Bunker offers less camera motion |

## Against the accepted records

- **0001:** what is shown of a meter is in the hash, and is made of whole numbers and `Fx`. The numbers for the picture are read from it and never written back.
- **0019:** a meter is still one small text file, and its format is unchanged.
- **0024:** what a meter shows and plays, the sway, the shake, the settings and the crash folder are in crates. The starter only hands over its values and its sounds. A project folder without Rust, such as the sample, has all of it.
- **Crashes, in `engine-1.0-answers.md`:** a folder with log, facts about the computer and session, and nothing is sent.
- **No new library and no new file format.** `tickora-app` now uses `tickora-project`, a crate of ours, to read meters. New places for files, not in any record: `samples/` in the starter and `crashes/` in the data folder. The first is an open choice below.

## Forms that wait for Felipe

The features are in his answers for 1.0; how they look in files is not. This branch is not joined before he has chosen. It also changes the renderer, and the look of the mine has that turn.

| Form | Built | Other options |
| --- | --- | --- |
| `shows` in a meter file | The list the file had already, now with its effects: one entry for each effect, with `from`, `to`, `strength` | One fixed look for each kind of meter, nothing to set / A script or graph sets the effects |
| The sample | A small project, `samples/fear`, beside the levels of the starter | A meter in the starter itself, with new hashes for every level / Only a page in the guide |
| What a crash folder holds | `log.txt`, `computer.txt`, `session.tkil` and `session.txt`, in `crashes/<second>/` | One archive to send / The last picture as well / Only the log and the session |
| `--limit` | An option in milliseconds beside `--measure` | A number in `tickora.json` / A field of a scenario |

## Choices taken, still open

Each was built as the first option. None is an architecture decision.

| Choice | Built | Other options | How to undo it |
| --- | --- | --- | --- |
| Where the sample meter lives | A small project of its own, `samples/fear`, because a file in `meters/` belongs to every level of a game and would change every hash | A file in `meters/` of the starter, and new hashes / Meters that name their levels | Move the two folders into the starter |
| The heartbeat | `thud_soft.wav`, half a second long, in a loop. No new recording | A recorded heartbeat / Faster beats with more fear, as in Amnesia | `file` in the meter file |
| Bars on the screen | Thin, without a word, top left | With the label of the meter / A picture for each | `ShownMeters::draw` |
| Head movement at the start | 10, all of it, as Amnesia has it | 5 / 0 | `head_movement` in `Settings::default` |
| How far the head moves | 2 cm down and 1.2 cm aside walking, 3.6 and 2 running | Less / More | The constants in `head.rs` |
| The colour step | Moves the lost part of a colour | Only shows how others see it / A choice of colours for lamps and marks | `ColourBlind::rows` |
| Colour blindness at less than full strength | Not offered | A slider for strength | |
| Facts about the computer on Windows | Asked of the system through PowerShell, as the message box is | The crate `sysinfo`, more code for three lines of text | `computer` in `crash.rs` |
| Old crash folders | Kept until the player deletes them | Keep the newest ten | |
| `--limit` | Compares `p99_ms`, over all frames | Leave out the first second | `too_slow` in `measure.rs` |

## What it costs

- **Meters:** no new step. Dark edges, grain and less colour use the grading that a level with any of them has already; a level without them changes from the plain end step to that one while an effect is above 0.
- **Colour-blind mode:** one more pass over the picture, one read of a pixel, two powers and a table. Off, which is the default, it does not exist: no pass, no texture, no pipeline.
- **Head movement:** nothing on the graphics card.

Measured in the dark room at 1920x1080 on an RTX 3060, release build, the median of nine frames, timed on the card, while other work was running on the computer:

| | The end steps together |
| --- | --- |
| Colour-blind mode off | 1.05 ms |
| Protanopia, deuteranopia or tritanopia | 1.66 ms, so 0.6 ms more |
| Fear at its most, mode off | 1.08 ms, so 0.03 ms more |

**Not measured on a GTX 1080**, the card that counts, nor in the mine. The time of whole frames went up and down by more than these steps cost, so it says nothing here.

`tests/meters.rs` of the starter writes `what_it_costs.txt` beside its pictures.

## Tests

| Test | What it shows |
| --- | --- |
| `tickora-app/src/meters.rs` | Up and down, the strongest counts, a jump is followed smoothly, a bar only as the file says |
| `starter/tests/meters.rs` | Fear in the sample: picture and sound grow smoothly in the dark and go away in the light; a save in the middle goes on with the same hashes |
| `tickora-app/src/head.rs`, `starter/tests/head.rs` | The sway follows the steps and never jumps; 5 is half of 10; 0 is still; the hash is the same |
| `tickora-render/src/colours.rs`, `tests/colour_blind.rs` | Pure colours against the published tables, also on the drawn picture; grey stays; colours that look alike are more than twice as far apart |
| `tickora-app/src/crash.rs`, `run.rs` | A game that breaks leaves one folder without the user's name, and its session breaks again |
| `tickora-app/src/measure.rs`, `run.rs` | A limit that is kept, and one that is not |
