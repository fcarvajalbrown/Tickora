# Scenario files

A scenario is a JSON file that seeds a simulation, feeds it inputs at fixed ticks, runs it to a final tick and checks assertions along the way. It is the way a game built on Tickora proves its behaviour without an editor.

## Top level

| Key | Required | Meaning |
| --- | --- | --- |
| `name` | no | Free text shown in reports. |
| `host` | no | The simulation the scenario runs on: `"arena"` (the default), `"lighting"`, the fixed room for lighting work described in `docs/screenshots.md`, or `"mine"`, the coal-mine game (see "The mine host" below). A game registers its own names (see "Hosts and binaries"). The lighting host takes no inputs; its only state is the tick. |
| `seed` | yes | Unsigned 64-bit seed, as an integer or a decimal string for values above 2^53. |
| `start` | no | Where the run begins, on a host with more than one start. The mine has `"surface"`, the default, `"underground"` and `"dream"`. A name the host does not know is a scenario error. |
| `inputs` | no | List of `{ "at": tick, "inputs": [...] }`. Each input is the same object `tickora_step` takes. Ticks strictly increasing. |
| `run_to` | yes | Final tick, at most 1,000,000. At least the last input tick + 1 and at least the last assertion tick. |
| `expect` | yes | List of assertions. |

Unknown keys are rejected at every level.

## Ticks

Inputs `at: t` are applied in the step that moves the simulation from tick t to t + 1, as `InputLog` records them. An assertion `at: t` is checked when the tick equals t, so `at: 0` is checked before any step runs.

## Assertions

Each entry has `at` and exactly one check:

| Check | Shape |
| --- | --- |
| State hash | `"state_hash": "<decimal u64>"` |
| Replay hash | `"replay_hash": "<decimal u64>"` |
| Live entities | `"entities": <int comparison>` |
| One component | `"component": "health", "count": <int comparison>` |
| Query | `"query": ["position", "velocity"], "count": <int comparison>` |
| Field | `"entity": { "index": 0, "generation": 0 }, "field": "health.hp", "value": <value comparison>` |
| Screenshot | `"screenshot": "goldens/arena/top-600"`, plus optional camera keys and `"tolerance"` |
| Audio | `"audio": [from, to]` plus one audio check, below |

An int comparison is `{ "eq": n }`, or `{ "min": n }`, `{ "max": n }` or both.

A field value comparison depends on the field type:

- Int: an int comparison.
- Bool and Text: `{ "eq": value }`.
- Fx: `{ "raw": "<decimal i64>" }` for an exact Q32.32 match, `{ "raw_min": ..., "raw_max": ... }` for a raw range, or `{ "approx": 1.2, "tol": 1e-6 }`. The approximate form converts the field with `to_f64` for the comparison only; nothing flows back into the simulation.

An assertion on a dead entity, an unknown component or an unknown field fails with a message.

## Screenshot assertions

A screenshot assertion renders the simulation at its tick and compares the frame with a golden image.

- `screenshot` names the golden folder, relative to the scenario file. For an inline scenario over MCP it is relative to the server's working directory.
- The frame takes the same keys as `tickora_screenshot`: `camera`, or `viewport`, `location`, `rotation`, `fov` and `ortho_width`, plus `width`, `height`, `view_mode`, `show_grid`, `gamma` and `shadow_quality`, with the same defaults and the same per-viewport rules. Without `viewport` or `camera` the frame uses the host's default viewport: `perspective` for `mine` and `lighting`, `top` for `arena`.
- The folder holds one golden per bucket, `<platform>_<backend>.png` (for example `windows_dx12.png` or `linux_vulkan.png`), and alternatives `<bucket>.alt1.png`, `<bucket>.alt2.png` and so on. The frame passes if it matches any golden of its bucket; a failure reports the closest one.
- `tolerance` is a preset name or an object. Presets: `"zero"` (the default) is an exact match; `"low"`, `"medium"` and `"high"` are Unreal's presets, allowing 16, 24 and 32 per channel, a share of 0.10 in any 16 by 16 block and 0.02 over the frame, with the neighbour search on. The object: `red`, `green`, `blue` and `alpha` are the largest allowed difference per channel (0 to 255, default 0); `max_local_error` is the largest share of differing pixels in any 16 by 16 block, and `max_global_error` the largest share over the whole frame (0 to 1, default 0); `ignore_aa` (default true) lets a pixel match a golden colour in any of its 8 neighbours; `sees_dark` (default true) compares a second time with both pictures brightened, and both comparisons must pass. The result gives the second one as `brightened`.
- The frame is the scene alone, without the game's text. `"overlay": true` draws the text over it as the player sees it, perspective only; many such frames in one run also draw faster, because the pictures of the surfaces stay on the graphics card between them. `docs/design/film.md` uses this to film a run.
- A frame that differs is told with the number of pixels, how far they are off, and the mean brightness (0 to 255) of twelve parts of the picture, drawn and stored, so a dark or missing part shows without opening the picture.
- A missing golden fails the assertion and names the file to record. A machine with no graphics adapter cannot evaluate the assertion, so the run is a scenario error.

## Audio assertions

The host renders one block of audio per tick, offline: 800 stereo samples at 48,000 Hz and 60 ticks per second, 24-bit integers. The block for tick t is the sound of the step from t to t + 1, so it exists once the simulation reaches t + 1.

- `audio` is the half-open tick range `[from, to)` the check covers, with `from <= to <= at`.
- Exactly one check follows:

| Check | Shape |
| --- | --- |
| Hash | `"hash": "<decimal u64>"`, FNV-1a over the per-tick block hashes in order |
| Peak | `"channel": "left"` or `"right"`, `"peak_dbfs": { "min": x, "max": y }` (either bound or both) |
| RMS | `"channel": "left"` or `"right"`, `"rms_dbfs": { "min": x, "max": y }` |
| Voices | `"voices": <int comparison>`, the most voices active in any tick of the range |
| Clipped | `"clipped": <int comparison>`, samples the master ceiling clamped |
| Loudness | `"loudness_lufs": { "min": x, "max": y }`, integrated LUFS over the range as listen.py measures it |
| Onsets | `"onsets": <int comparison>`, transients found in the range (a 10 dB rise over the last 0.3 s) |
| Sound | `"sound": "<name>"`, `"starts": <int comparison>`, voice starts of that sound in the range |

- Levels are dBFS against 2^23, computed from exact integer peaks and sums of squares; only the final dB value is a float. A silent range reads `null`: it passes a `max` and fails a `min`.
- Loudness, onsets and sound are heard: the host replays the range once per run and every heard check on that range shares the result. A range gated to nothing (under 0.4 s, or silent) reads `null` loudness, with the same `min` and `max` rule. Onsets need at least 3 ticks; a shorter range fails with the reason. Loudness reads about 0.25 dB below a strict BS.1770 meter, because listen.py's K-weighting is an approximation that the port keeps.
- A golden WAV is never compared. The hash pins the audio exactly; `--wav` writes it out to listen to.

## The mine host

`"host": "mine"` runs the game of `docs/design/phase-9-playable-mine.md` through the same `tickora-mine` simulation the window runs, so a scenario is a scripted playthrough.

Without `start` the player begins in the lamp room on the surface, facing its shut door, with no lamp: `lamp` and `wind` do nothing until `use` beside the racks takes one, which lights it and opens the door. The generator burns no fuel until the player reaches the foot of the stair (`player.descended`). With `"start": "underground"` the player begins at the foot of the vault with a lamp in hand and the door already open, as every run did before the surface existed. `mine-surface-win.json` plays the whole way from the lamp room to the lift, and `mine-shut-out.json` waits in the lamp room until the way in falls; the other mine scenarios start underground. `mine-weak-roof.json` runs under a cracked roof and dies, and `mine-weak-roof-walk.json` walks under the same one. `mine-crank.json` never touches a fuel can and cranks the cage down by hand. `mine-prop.json` props a cracked roof and runs under it, and `mine-prop-drop.json` drops a roof between a hunted player and the monster. `mine-hide.json` walks under the Hide, which screams in his face and puts the lamp out. `"start": "dream"` begins in the dream after the lift, and `mine-dream.json` falls there with a gangway, wakes in the stable, drops the Blind Mare with a gangway, cranks the gate and walks out.

Inputs are strict: every listed key is required, any other key is rejected, and a bad input fails the whole step.

| Input | Shape |
| --- | --- |
| Move, held until changed | `{"type":"move","forward":1,"right":0}`, each -1 to 1 |
| Run, held | `{"type":"run","on":true}` |
| Look, relative | `{"type":"look","yaw":9000,"pitch":0}`, hundredths of a degree, -36000 to 36000; positive yaw turns right |
| Lamp toggle | `{"type":"lamp"}` |
| Lamp shutter, between beam and glow | `{"type":"shutter"}`; a new game starts with it shut, as a beam |
| Wind the lamp, held | `{"type":"wind","on":true}` |
| Hold the use key, for the lift's crank | `{"type":"hold","on":true}` |
| Use | `{"type":"use"}` |
| New attempt, in the dream from the stable | `{"type":"restart"}` |
| New game from the start of the run, out of the dream too | `{"type":"begin"}` |

Walking covers one 3 m tile in 75 ticks and running in 40, so routes can be written tile by tile.

Entities keep these indices, all with generation 0: 0 is the player (`player`, `lamp`, `location`, `listener`), 1 the monster (`monster`, `location`, `hearing`, and `heard_noise` once it has heard something), 2 the generator (`generator`, `location`), 3 the lift (`hoist`, `crank`, `location`), then one per fuel can (`fuel_can`, `location`). The door of the lamp room (`door`, `location`) comes after them. The Hide (`hide`, `location`) comes last, and its `hide.stage` is `away`, `hanging`, `dropping`, `bursting`, `flying` or `crawling`. A picked-up can is despawned and its index can be reused by a sound or a noise. Useful fields: `player.outcome` (`playing`, `escaped`, `caught`, `crushed`, `shut_out`, `fallen`), `player.cans`, `lamp.on`, `lamp.held`, `lamp.shut` (true for the beam, false for the glow), `door.open`, `monster.mode` (`patrol`, `investigate`, `hunt`, `search`), `monster.sees_player`, `generator.running` and `generator.fuel` (ticks left), `hoist.travelled` (the cage lands at 720), `crank.turning` and `crank.turned`. The ceiling lamps are lit exactly while `generator.running` is true.

The mine host is in `crates/tickora-mine-mcp`, so mine scenarios run through its binary: `cargo run --release -p tickora-mine-mcp -- scenario scenarios/mine-win.json`.

The `scenarios/mine-*.json` files are written by a bot, `crates/tickora-mine-mcp/examples/mine_bot.rs`. After a rule change that moves the playthroughs, rewrite them with `cargo run --release -p tickora-mine-mcp --example mine_bot -- scenarios`, or name some of them after it, such as `win roof`; `-- playtest <folder> --seeds 2000` plays bots over many seeds and reports how they fare (`docs/playtests.md`).

## Hosts and binaries

A host is a simulation behind the `tickora_mcp::Host` trait, registered under a name. Besides stepping, hashing and rendering it returns its input log as bytes and reads one back as inputs (`input_log`, `read_log`; a host with several starts also names them in `start_at`, `start` and `start_of_unmarked_logs`; `tickora_mcp::host::batches` does the reading for any `InputCodec` command). `tickora-mcp` registers `arena` and `lighting`. `tickora-mine-mcp` registers those two and `mine`, and takes the same commands, so wherever this page says `tickora-mcp` it runs mine scenarios too.

A new game does not write that trait by hand: `tickora_mcp::GameHost` implements it for a simulation with the `Playable` and `Words` traits, as `templates/starter` does (`docs/making-a-game.md`).

A game gets the MCP server and the scenario CLI with a binary of its own:

```rust
use std::process::ExitCode;

use tickora_mcp::Registry;

fn main() -> ExitCode {
    let registry = Registry::builtin().with("cellar", "one room with a lamp", CellarHost::new);
    tickora_mcp::run(registry)
}
```

With no arguments the binary serves MCP on stdio with the default host; `--host <name>` serves another one, as in `tickora-mine-mcp --host mine`. The state tools report the active host, and the server instructions describe the loop an agent works in: step, look, listen, prove.

`CellarHost::new` takes the seed. The first registered name is the default; `Registry::new()` starts empty, for a binary without the built-in hosts. A scenario with no `host` key runs on the default.

## Running

- CLI: `tickora-mcp scenario <file>...`, with `--json` for the full report. Each file runs on a fresh simulation of its `host`. Exit code 0 when every assertion passed, 1 when one failed, 2 when a file is malformed. With no arguments, or `--host <name>`, the binary serves MCP on stdio.
- Recording goldens: `--record` writes or replaces each screenshot's `<bucket>.png`, and `--record-alternative` adds the next `<bucket>.altN.png`. A recorded screenshot counts as passed and prints `RECORDED <path>`. The two flags cannot be combined, and the MCP tool never records. On Windows 10 record on the graphics card, without `TICKORA_ADAPTER=software`: the software drawing there leaves the bloom out.
- New hashes: `--new-hashes` writes the state and replay hashes the run ended with over the old ones in the file and prints `WROTE <file>`, but only when every other assertion holds. A changed level or speed needs it; a run that no longer ends as it should needs new inputs.
- Listening: `--wav <path>` writes the whole run of one scenario file as a 24-bit stereo WAV and prints `WROTE <path>`. The host replays its input log on a fresh simulation to produce the samples, so a run of any length keeps only per-tick summaries in memory.
- Hearing: `--listen` prints, after the report, the reading of the whole run of one file (listen.py's summary with ticks beside seconds) and the sound list: every voice start with its take, gain, pitch, distance and per-channel level, every end, and every start dropped at the voice cap. `--sheet <path>` writes the spectrogram PNG: log frequency from 20 Hz to 20 kHz, a short-term loudness strip and a centroid strip, cyan transient marks along the top and a dashed line per sound start. With `--json` the sound list, every measure and the reading go into the report as `hearing`. `--wav`, `--listen` and `--sheet` share one replay pass. A run is heard up to 36,000 ticks.
- MCP: `tickora_run_scenario` with exactly one of `path` (relative to the server's working directory) or `scenario` (the object inline). It runs on a fresh simulation of the scenario's `host` and leaves the live one untouched. A failed assertion is a normal result with `passed: false`; a malformed scenario is a tool error.

Every assertion is evaluated; a run does not stop at the first failure.

## The tests over all scenarios

`tickora_mcp::every` runs a list of scenario files and tells of each one that failed: which checks, at which tick, what was found, and the hashes it ended with. It goes on after a failure, also after a file that cannot be read or a run that panics. Each check has a kind: `state` and `replay` for the hashes, `event` for a field or a count, `sound`, and `picture`.

The play and the pictures are two tests, so a new look never hides a change of the rules:

| Test | Scenarios | Checks |
| --- | --- | --- |
| `play_ends_as_it_should_in_every_mine_scenario` | the 19 of the mine | all but the pictures; it draws nothing, and must always pass |
| `every_picture_of_the_mine_is_like_its_stored_one` | the 4 of the mine with pictures | the 14 pictures alone; it fails from a change of the look until the new one is accepted and recorded |
| `play_ends_as_it_should_in_every_scenario_in_the_repo` | `arena` and `lighting` | all but the pictures |
| `every_picture_in_the_repo_is_like_its_stored_one` | `arena` and `lighting` | their pictures |

The first two are in `crates/tickora-mine-mcp/tests/scenario.rs` and were one test before, `every_mine_scenario_has_its_expected_outcome`. The others are in `crates/tickora-mcp/tests/scenario.rs`. A file that ends in `.fail.json` must fail, and is judged whole by the test of the play.

The mine's scenarios hold no `state_hash` and no `replay_hash`: they check places, outcomes and sounds. A change that keeps all of those is not seen here.

## From a live run

- `tickora_export_scenario` writes the live run as a scenario file: its host, start, seed, every recorded input, `run_to` at the current tick, and assertions of the state hash, replay hash and audio hash of the whole run. `tickora_run_scenario` on the same path proves it replays. Add assertions about what the run shows before keeping the file as a test.
- `tickora_save_log` writes the recorded inputs to a `.tkil` file and a `.txt` beside it with the host, the start if the host has several, the seed, ticks and hashes. The coal-mine game saves its sessions in the same format, without the host line, in the player's data folder; `--data work` keeps them in `work/sessions/`, where `tickora_load_session` can read them. A mine log whose sidecar names no start was saved before there were two, and is replayed from underground.
- `tickora_load_session` replays such a session on the active host, up to `tick` if given, and makes it the live simulation. `matches_recorded` compares the hashes when the whole session is replayed. A bug hit while playing the mine is loaded with a server started as `tickora-mine-mcp --host mine`.
- `tickora_save_game` writes the whole state of the live run to a `.tksave` file, and `tickora_load_game` puts it back without replaying. `matches_saved` says whether the state hash is the one that was saved. A scenario exported after a load leaves the audio hash out, as the sound before the load was not heard. `docs/design/saving.md` describes the file.

File arguments of the MCP tools are relative and stay inside the server's working directory, links included, and so do the golden folders a scenario names when it runs over MCP. The rules are in `docs/mcp.md`. The command line is not restricted.
