# One program that plays any project folder

A plan for ADR 0024: the rules that make a level playable move from `templates/starter/src` into the engine, and one ready-made program plays any project folder. Rust stays open to those who want it. Nothing is built yet. Every choice that is Felipe's is listed under "Questions for Felipe", and no step that needs one starts before its answer.

This serves step 7 of a game, production: a maker joins levels from start to end without building anything.

Nothing here was run. Every statement comes from reading the code of `main` at 61e04872, the waiting branches, Frictional's public source and the folder of The Bunker on this computer.

## The plan in short

1. First make the move safe: pin both hashes of all ten scenarios of the starter. Today one of ten pins them.
2. Then mend two things that already stand in the way and need no answer: a project folder gets its own models and sounds, and its own title.
3. Then move the files as they are, with no change inside them, into one engine crate. The starter keeps its tests and only passes the engine's game on.
4. Then add the program, and one by one let text say what Rust says today: which engine it needs, the numbers, the keys, the words, the look.
5. Last, the editor and `tickora-new` use it, and a folder game is packaged.

The hashes of the ten scenarios stay the same through every step. Each step ends in a check that can fail.

## Steps

"Files" are the ones a step changes. "Needs answer" is the number of the question, further down, that must be answered first.

| # | Step | Files | Needs answer | Check that can fail |
| --- | --- | --- | --- | --- |
| 0 | Pin `state_hash` and `replay_hash` at the last tick of the nine scenarios that lack them, and one test that plays all ten | `templates/starter/scenarios/*.json`, `tests/scenarios.rs` | nothing | The test passes on Windows and Linux, and fails when `WALKER.walk_cm_per_tick` in `tuning.rs` is changed by one |
| 1 | A project folder owns its models and sounds: `ASSETS` and `BANK` stop being one per program and are opened from the folder | starter `assets.rs`, `sounds.rs`, `level.rs`, `cellar.rs`; `tickora-mcp/src/game.rs` (`assets`, `mixer`) | nothing | A copy of the starter's folder with a model that only the copy has, played with `--project`, draws that model and lists no fault |
| 2 | The title and the help text come from the project while the program runs, not from constants | `tickora-app/src/game.rs`, `run.rs`, `window.rs`, `starts.rs`; starter `game.rs` | nothing | Two folders with two names give two window titles; `coal-mine --help` is the same text, byte for byte |
| 3 | Move the fourteen source files as they are into one engine crate; the starter's `lib.rs` passes them on under the old names | new crate; `templates/starter/src`, `Cargo.toml` | 1 | All 18 test files of the starter pass without one edit; the ten pinned hashes are equal |
| 4 | The program and its tool server, in the engine: it plays the folder it stands in, or the one named with `--project` | new crate, two small programs | 1, 2 | A folder with `tickora.json`, `levels`, `items`, `languages` and `assets`, and no `src` or `Cargo.toml`, replays a recording of the starter to the same hashes |
| 5 | A project says which engine it needs; a program that is too old says so and stops. Unknown settings in `tickora.json` are told, not kept in silence | `tickora-project/src/folder.rs`, `read.rs`; the program | 3 | A folder that asks for a newer engine ends with exit code 2 and one sentence naming both versions; every folder of today still plays |
| 6 | The numbers of `tuning.rs` are read from text. A folder without that text plays with today's numbers | new crate: `tuning.rs` and its users; `tickora-project` | 4, 5 | Without the file the ten hashes are equal. With a slower walk, `win` no longer reaches its door, and an older recording is told as made before a change |
| 7 | Keys at the start, the list of settings, the words on screen and the numbers of the look are read from text | new crate: `game.rs`, `screens.rs`, `look.rs` | 4 | A folder that puts the lamp on another key shows it in `--help` and on the controls page; the pictures of the four `look` scenarios do not change without the file |
| 8 | The starter's own rules that every game gets today can be switched off: the lamp that runs down, the hum of the room | new crate: `cellar.rs`, `look.rs` | 4 | A folder that says "no lamp" has no `lamp` in `tickora_list_components`; the ten hashes are equal |
| 9 | The editor's own program plays a project, and `tickora-new` makes a folder, or a crate when asked | `tickora-editor/src/main.rs`, `tickora-new`, `templates/` | 6 | `tests/editor.rs` passes against the editor's own program; a new folder game is played; a new Rust game builds and passes the starter's tests |
| 10 | A folder game is packaged with the ready program under the game's name | `tools/package`, `.github/workflows/package.yml` | nothing (ADR 0025) | The "play" job, on a computer without Rust, plays a game that never had a `Cargo.toml` |

**Steps that need no answer at all: 0, 1, 2 and 10.** Steps 0, 1 and 2 can start today.

**Side by side.** 0, 1 and 2 touch different files and can run together. After the move, 4 and 5 can run together. 6 goes alone: it touches every file that uses a number. 7 and 8 both change `look.rs` and go one after the other. 9 can run beside 6 to 8. 10 waits for 4.

**Size.** Step 3 moves 5,078 lines and changes none of them. Steps 1 and 6 are the two with real risk, because they change code that the hashes pass through.

### Levels drawn with letters

They go on working. Step 3 moves their code untouched, and `win`, `lose` and `look` play the cellar, which is drawn with letters, so their pinned hashes prove it at every step.

The cost is named here: the cellar's own game (a door, a flask, a hatch and a creature placed by letters) rides inside every game's program from then on. Taking it out is a later choice of Felipe's, tied to the ROADMAP line "the cellar from placed pieces". It would change three hashes on purpose and is not part of this plan.

### Rust stays open

`rooms` and the coal mine keep their own rules on `tickora-app` and are not touched: they already show that a game can be a crate. For a game on the moved rules, see question 6.

## What each part of the starter's source is

| File (lines) | A rule every game needs | A number a maker tunes | This game's own | A look |
| --- | --- | --- | --- | --- |
| `cellar.rs` (1,284) | 74-102 the state; 192-205 solids; 217-420 what the window reads; 473-530 sounds of things; 538-650 commands; 652-664 use; 692-808 ending and walking; 894-1066 going to another level, checkpoints; 1069-1238 step, hash, save, load, tools | 48, and each use of `tuning::` (35 places) | 51-72 `Action`; 105-109, 117-123, 151-164 door, flask and creature from letters; 129-137 a lamp and oil for every player; 182-186 the room's hum and the breath; 207-215, 383-386, 396-400, 421-459, 665-690 the door and the flask; 810-892 the hunt among letters; 1106-1113, 1240-1245 | none: 1198-1213 call `look` and `game::words` |
| `level.rs` (816) | 60-324 a level becomes a plan; 525-797 the folder, the first level, languages, the mark of a level, exits | 37, 39 (the floor's model by name), 40 | 42-56, 371-415, 440-452 letters; 454-514 walking on squares of one named floor model | none |
| `things.rs` (468) | all of it but the numbers | 22-26; 371-376 | none | none |
| `solid.rs` (157) | 93-136 | 14-15 | 56-91, 126-135, 138-157 walls and paths from letters | none |
| `parts.rs` (117) | `Outcome`, `Player` | none | `Lamp` (29), `Door`, `Flask`, `Gait` (34-46) | none |
| `command.rs` (141) | all: the inputs, in an order that recordings rely on | 4-7 limits | none | none |
| `layout.rs` (65) | 41-64 a grid round the floors | none | 3-39 the letters | none |
| `tuning.rs` (99) | none | all | `CREATURE` (63-83) serves only letters; a placed creature has its numbers in the level | none |
| `sounds.rs` (139) | 31-139 | 28 reaches | 16-29 the names of this game's sounds | none |
| `assets.rs` (46), `added.rs` (39) | all; step 1 changes `assets.rs` | none | none | none |
| `look.rs` (521) | 64-215, 347-521 drawing a level | none | 216-345 rooms, door and creature of letters | 21-48 |
| `game.rs` (1,099) | 195-981 the window: menus, saving, pages | 40-42; 60-150 the keys; 227-231 names and help | none | 983-1099 words on screen |
| `screens.rs` (68) | none | 12-22 the settings shown; 63-67 | 24-25 two hints | 10; 26-49 the words |
| `lib.rs`, `main.rs`, `bin/` (38) | stay in a Rust game, a few lines each | | | |

Where each goes: rules into the engine crate (step 3); numbers and looks into text with today's values as the default (steps 6 and 7); this game's own stays in the engine, switched on as today, until step 8 or the later choice on letters.

`cellar.rs`, `level.rs` and `things.rs` cannot move alone. `cellar.rs` draws through `look.rs` and writes through `game.rs` (1198-1213), and `level.rs` reads `assets.rs`, `sounds.rs` and `screens.rs`. So the move is the whole source, 5,078 lines, not 2,600.

## What a folder must say in text

| What | In Rust today | Already in a file? |
| --- | --- | --- |
| Title | `Game::TITLE`, `game.rs:228`; the window title is fixed when the program is built (`tickora-app/src/window.rs:93`) | Half: `name` in `tickora.json` is shown on the title screen (`game.rs:284`) |
| Folder for saves and settings | `Game::NAME`, `tickora-app/src/run.rs:47`, `:96` | No |
| First level | | Yes: `first_level` (`level.rs:531-545`) |
| Saving, reading, first language | | Yes: `saving`, `reading`, `language` |
| Languages, items, meters, kinds, scripts, graphs, materials, music | | Yes, one file each |
| Win and lose, in a level of placed things | | Yes: an event or a meter ends the game, won or lost, with its text (`cellar.rs:692-699`) |
| The two ending lines, the two hints, the ending sounds | `screens.rs:24-31`, `sounds.rs:16-26` | No. A sound is replaced today by a file of the same name in `assets/audio` |
| Walking, running, body, eyes, reach, loudness, lamp seconds | `tuning.rs` | No |
| A placed creature's numbers | | Yes: twenty settings on the object |
| Keys and controller layouts at the start | `game.rs:60-116` | No. What a player changes is a file already, `controls.txt` |
| Which settings a player sees | `screens.rs:12-22` | No |
| Field of view, lamp colour and beam, background | `look.rs:21-48` | No |
| The program's icon | `build.rs`, `icon.ico` | No. A folder game has the engine's icon until the packager can set one: a loss, named |
| The name under which tools and scenarios call the game | `bin/starter-game-mcp.rs`, `"host"` in each scenario | No |

## Finding a folder, a newer project, and a game's own Rust

- **Finding.** Nearly there. `--project FOLDER` exists (`tickora-app/src/options.rs:14`), and without it the game takes the folder that holds `assets` beside the program (`assets.rs:30-41`, `level.rs:525-529`). What is wrong: with `--project` the levels come from the folder, but models and sounds still come from beside the program. Step 1 mends that.
- **Newer than the program.** Today each file carries a format number, and another number is refused with a sentence (`tickora-project/src/read.rs:117-123`). But a setting in `tickora.json` that the program does not know is kept and ignored without a word (`folder.rs:95`, `:184`), so a newer project is half read. Step 5 closes this; how is question 3.
- **A game's own Rust.** After step 3 a Rust game is what the starter is then: a crate that names the engine's game in its `main`. How it adds or replaces a rule is question 6.

## The work that waits

All five branches change files that move. Lines added and removed in `templates/starter/src`, at the branch tips of today. The four others each hold `ci-once`, three of them an older copy; their own lines are in the last column.

| Branch | In the files that move, against `main` | Its own, beyond `ci-once` |
| --- | --- | --- |
| `overnight/ci-once` | `cellar.rs` +6 -1, `game.rs` +132 -27, `level.rs` +16 -2, `screens.rs` +2, `things.rs` +17: 173 added | the same |
| `overnight/hunter-placed` | 180 added | `assets.rs` +5, `level.rs` +1, `look.rs` +1 -1 |
| `overnight/machines` | 239 added | `cellar.rs` +48 -11, `things.rs` +18 -1 |
| `overnight/bake-light` | 257 added | `level.rs` +10 -1, `look.rs` +74 -29 |
| `overnight/meters-comfort` | 251 added | `cellar.rs` +24, `game.rs` +29, `look.rs` +23 -1, `screens.rs` +2 |

No branch adds a new file to `templates/starter/src`.

- **Steps 0 and 3 do not wait, and the branches do not wait for them.** Step 3 renames whole files and changes nothing inside, so a branch made before it still merges: git follows a file that moved unchanged.
- **Steps that change the inside of a file come after the branch with the most lines in it**, or the branch is brought up to date after. Step 1 (`assets.rs`, `level.rs`) after `hunter-placed` and `bake-light`. Steps 2 and 7 (`game.rs`, `screens.rs`, `look.rs`) after `ci-once`, `bake-light` and `meters-comfort`. Steps 6 and 8 (`cellar.rs`) after `machines` and `meters-comfort`.
- The branches wait for Felipe's answers on their own file formats (`notes/decision-audit.md`, findings 7, 13 and 14). If those answers take long, steps 1 and 2 go first and the branches are brought up to date: the lines that meet are few.
- What the branches add lands in the engine after the move, as rules, with no further work.

## What it costs

Read from the code and from pages already measured; nothing new was measured.

- **Build time.** A maker without Rust builds nothing. The pages give 2 min 08 s for the mine and 4 min 27 s for the editor from nothing on six cores (`docs/build-times.md`); the starter was never measured. For a Rust game the same crates are compiled, and its own changes no longer compile the 5,078 lines of rules again. A change to the rules compiles the games after it, as a change to any engine crate does.
- **Size.** The starter's program is 22.9 MB and its own content about 5 MB (`docs/design/packages.md`). A folder game is its content plus that one program.
- **Start time.** A few small text files more, beside five levels. The start is spent on models, pictures and sounds, which does not change. Step 1 must not load them twice: the check is the time of `--headless --ticks 1` before and after.
- **Frame time.** None expected. The renderer is not touched. The numbers are already built into structs while the game runs, some of them every tick (`tuning::body()` at `cellar.rs:736`, `tuning::person()` at `:869` and `:1230`), so reading them from the project is not slower. Steps 1 and 6 confirm it with `--headless --measure` before and after.

## Questions for Felipe

In the order in which they block a step. Each has one recommended option, what Amnesia does and what a change costs later.

**1. Where do the moved rules live, and what are the crate and the program called?** Blocks step 3.
- A new crate above all the others, `tickora-game`, and a program `tickora` (Recommended). The rules use the window, the tool server, objects and physics at once, so no existing crate can hold them without also loading the mine with objects and physics it does not use. The name says what it is: the game that every project is.
- The same, under other names: `tickora-rules`, or a program called `tickora-player`.
- Inside `tickora-app`: no new crate, but the mine and `rooms` then carry the rules of a game they do not play.
- Amnesia: one program named after the game, with the rules inside it. Unreal: one ready program for projects without C++, renamed for each game.
- Later: a rename across the build files and the pages. Cheap before 1.0; after 1.0 the public names are promised.

**2. How does the program find its game?** Blocks step 4.
- The folder the program stands in, or the one named with `--project` (Recommended). Both exist today, so nothing new is promised, and a finished game is the program beside its folders, as ADR 0025 says.
- Also a `mods` folder with a list to choose from at the start. This is custom stories, a later line of the ROADMAP, and can be added then.
- Amnesia: The Dark Descent takes the path of its settings file as the one word after the program's name, and reads a custom story from a folder with `custom_story_settings.cfg`. The Bunker has a `mods` folder; each mod has `entry.hpc` and its own `main_init.cfg`.
- Later: adding ways to find a folder breaks nothing.

**3. What does a project say about the engine it needs?** Blocks step 5.
- One line in `tickora.json` with the least engine version; an older program stops and names both versions (Recommended). ADR 0024 says old games keep the program they were made with, and this line is how a folder says which one that is. A folder without the line plays everywhere.
- Only the format number of each file, as today. A project that uses a new rule and no new file is then played wrongly, without a word.
- Play anyway and list what was not understood.
- Amnesia: a custom story of The Dark Descent names no version. The sample mods of The Bunker carry only the mod's own version. Unreal's project file names its engine version.
- Later: easy to add, since a missing line means "any". Hard to take away once makers write it.

**4. Where do the numbers, the keys, the words and the look go?** Blocks steps 6, 7 and 8.
- One new text file beside `tickora.json` for the numbers and the look, and the keys in the form `controls.txt` already has (Recommended). `tickora.json` stays short, and no new form is invented for keys. A missing file or line means today's value, so no hash moves.
- Everything inside `tickora.json`.
- One file for each subject (player, lamp, keys, look), as items and meters have.
- The names of the file and of each setting are Felipe's too; the builder proposes them in a list before writing any.
- Amnesia: The Bunker has `config/main_init.cfg` for the name, the save folder and the first map, `config/game.cfg` for the numbers, and `config/default_user_keys.cfg` for the keys.
- Later: once makers have written such files, a change needs a converter. It is the cheapest today, with only the starter using it.

**5. Do the numbers count in the mark of a recording?** Blocks step 6.
- Yes, in the mark of the level, not in the state hash (Recommended). A recording made with other numbers is then told as "made before a change", as it is today for items and meters (`level.rs:649-657`). The state hash stays what it is, so the ten hashes do not move.
- No: a recording replayed with other numbers only shows different hashes, with no reason given.
- Amnesia: has no recordings to compare.
- Later: the mark can change in any release; `docs/compatibility.md` promises nothing about it.

**6. How does a game with its own Rust add or replace a rule?** Blocks step 9.
- Wrap or copy, and no hooks yet (Recommended). To add, the game's own simulation holds the engine's and steps it; to replace a rule inside, the game takes a copy of the rules crate, which is what every game has today. No Rust game on these rules exists yet to show which hooks are needed, and each hook would be a promise from 1.0 on.
- Named hooks now: before and after a tick, on use, a new kind of object with behaviour in Rust.
- The rules as scripts that a folder can replace, file by file. Large, and it changes what is hashed.
- Amnesia: in The Dark Descent the rules are inside the program and a custom story cannot change them. In The Bunker the rules are 282 script files, and the sample add-on replaces one of them to slow the lantern.
- Later: hooks can be added without breaking anything. Taking one away breaks the games that use it.

Not asked now, and blocking nothing here: whether the cellar's letters leave the engine once the cellar is made of placed pieces.

## Evidence

- **One scenario of ten pins its hashes.** `grep hash templates/starter/scenarios/*.json` finds only `workshop.json:71-72`. `tests/scenarios.rs` plays four of the ten.
- **The source is one knot.** `cellar.rs:38-46` names eleven sister files; `level.rs:32-37` names six.
- **Models and sounds are one per program.** `assets.rs:9` and `sounds.rs:31` are built once, from the folder found by `assets.rs:30-41`, which never looks at `--project`. `level.rs:139` opens the same folder for the solid shapes.
- **Names are fixed at build time.** `tickora-app/src/game.rs:99-101`; used in `run.rs:38`, `:47`, `:96`, `:101`, `window.rs:93`, `starts.rs:12-44`.
- **The editor's own program has no game.** `crates/tickora-editor/src/main.rs:4` starts with none; a game's editor is `templates/starter/src/bin/starter-game-editor.rs`. Play in a window starts the same program again with `--game --project` (`tickora-editor/src/apart.rs:34-47`).
- **The engine crates are ready for it.** `tickora-objects` names no window, renderer or asset crate; `tickora-app` names no objects, physics or project crate (their `Cargo.toml`).
- **The Bunker,** read in its folder on this computer: `config/main_init.cfg` (`GameName`, `MainSaveFolder`, `StartMap`, the list of its other settings files); `resources.cfg`; `config/game.cfg`; `mods/MinimalCustomMap` and `mods/MinimalCustomAddOn`, each with `entry.hpc` and `resources.cfg`; 282 `.hps` files under `script/`.
- **The Dark Descent,** Frictional's public source, `amnesia/src/game/LuxBase.cpp`: 207-262 reads `custom_story_settings.cfg` (`MapsFolder`, `StartMap`, `StartPos`, `Name`, `Author`, `ImgFile`); 648 and 679-681 take the settings file from the command line, else `config/main_init.cfg`.
- **Unreal,** from forum threads and not from Epic's manual: a project without C++ is packaged with the engine's ready `UnrealGame` program, and the project file has a line `EngineAssociation`. The details were not checked further.
- **Branch numbers:** `git diff --numstat origin/main...origin/overnight/<name> -- templates/starter/src`, and the same against `origin/overnight/ci-once`.
