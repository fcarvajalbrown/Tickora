# What stays compatible

**This is a proposal. Felipe has not accepted it, and nothing here is a promise yet.** Before 1.0 anything can change in any release. The changes are listed in `CHANGELOG.md`.

It proposes what a game, a scenario file or a saved session could rely on from 1.0 until 2.0, under Semantic Versioning.

## Would stay compatible

### Scenario files

- A scenario that parses in 1.0 parses in every 1.x, and each key, assertion and tolerance preset in `docs/scenarios.md` keeps its meaning and its default.
- New optional keys and new kinds of assertion can be added. Unknown keys are rejected, so a file that uses a new key fails on an older version instead of being half read.
- The exit codes stay: 0 when every assertion passes, 1 when one fails, 2 when a file cannot be read or parsed.
- Host names and inputs belong to the game that registers them. The engine keeps `arena` and `lighting`.

### MCP tools

These twelve names stay, with their arguments and the meaning of the keys they return:

`tickora_step`, `tickora_state_hash`, `tickora_list_components`, `tickora_query`, `tickora_get_entity`, `tickora_reset`, `tickora_run_scenario`, `tickora_screenshot`, `tickora_listen`, `tickora_save_log`, `tickora_load_session`, `tickora_export_scenario`

`tickora_save_game`, `tickora_load_game` and `tickora_creatures` are newer and not on this list yet.

The tools that edit levels (`tickora_open_project`, `tickora_level_picture` and the nine beside them) are not on this list yet, because the level file is still format 0.

- New tools, new optional arguments and new keys in a result can be added.
- Descriptions, error messages and the text of a reading are written for an agent to read. They can change, and nothing should parse them.
- The MCP protocol versions the server accepts follow the MCP specification, so old ones can be dropped.

### Saved sessions

- A `.tkil` file starts with `TKIL` and a format version, today 1. Every 1.x reads version 1. If the format changes, the version goes up and the older ones are still read.
- The engine keeps the container: the ticks, and the bytes of each input. What the bytes mean is the game's `InputCodec`, so a game keeps its old sessions readable by never reusing an input tag.
- A saved session is two files: the `.tkil` and a text sidecar beside it with the same name ending in `.txt`. Loading needs both, because the seed and the length of the run are only in the sidecar.
- The sidecar has one `key=value` per line, in any order: `seed` and `ticks` in decimal, `state_hash` and `replay_hash` in hexadecimal, and an optional `host`. Every 1.x reads a sidecar with these keys and keeps their meaning. New keys can be added if they are optional, and a reader ignores keys it does not know.
- A log that still loads can end in a different state, for the reasons under state hashes.

### Saved games

- A `.tksave` file starts with `TKSV` and a format version, today 1. A file of a newer format, a damaged one and one from another game are refused with the reason, and stay on disk.
- A game saved before an update keeps the player's progress after it: [0029](adr/0029-a-save-lives-through-an-update.md). It loads exactly only while nothing has changed. The record of the progress has a version of its own, today 1, and every 1.x reads version 1. `docs/design/saving.md` has the rules and says what is kept.

### Public Rust API

- The public items of `tickora-core`, `tickora-audio`, `tickora-render`, `tickora-app` and `tickora-mcp` follow Semantic Versioning: nothing is removed or changed incompatibly within 1.x.
- `tickora-mine`, `tickora-mine-mcp` and `coal-mine` are the demo, not the engine. They promise nothing.
- Raising the minimum Rust version is a minor release, noted in the changelog.

Two things need settling first. A lot is public today only because another crate or a test needed it, and that should be cut before it is frozen. And adding a public field to a struct that games build in full, such as `Scene3` or `SpotLight`, breaks those games. Either those structs get a constructor or a `Default` that games fill in from, or every new lighting feature needs a major version.

## May change in any release

- **State and replay hashes.** Any change to the rules, the components, the order they are registered in or the fixed-point math changes them. The promise is narrower: the same version, seed and inputs give the same hashes on Windows and Linux. After an upgrade, a scenario that pins a hash may need a new one.
- **Audio hashes**, for the same reason.
- **Pixels.** Renderer work changes frames, and goldens are recorded again when it does. Perspective frames also differ slightly between adapters, which is why they are compared with a tolerance.
- **Speed and memory use.**
- **The asset tools** in `tools/`, their specs and the baked files. They ship with the repository, not with the engine's API.
- **Settings files and command line options** of the coal mine.

## What a release would have to check

Today a test in `crates/tickora-mcp/tests/session.rs` checks the list of tool names. Still missing:

- A set of 1.0 scenario files and one 1.0 saved session, the `.tkil` with its `.txt`, kept in the repository and read by every later version.
- A test that compares the tool schemas with those of 1.0.
- A comparison of the public API against the last release.
