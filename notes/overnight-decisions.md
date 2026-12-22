# Overnight decisions

Branch `overnight/playable-mine`. Each entry: what was chosen, why, how to reverse it.

## Blocked

- **CI on this branch.** GitHub refused the push that added this branch to `.github/workflows/ci.yml`: the OAuth token has the scopes `gist`, `read:org` and `repo`, not `workflow`. The commit was taken off the branch so the rest could be pushed. No CI run covers this branch, so nothing here is verified on GitHub's Windows and Linux runners, and no golden comes from CI. To unblock: `gh auth refresh -s workflow`, then change `branches: [main]` to `branches: [main, overnight/playable-mine]` in `ci.yml` and push.

## Environment

- **Drive D: is not connected**, and the MSVC Build Tools live there, so the default Rust toolchain cannot link. Chose the `stable-x86_64-pc-windows-gnu` toolchain, installed next to the MSVC default, plus the assembler and `dlltool` from w64devkit 2.12.1 (free, open source) in the git-ignored `work/toolchain/`. `tools/build/gnu-env.sh <command>` runs any cargo command on it. Local results tonight come from this toolchain, while CI uses MSVC. Reverse: `rustup toolchain uninstall stable-x86_64-pc-windows-gnu`, delete `work/toolchain/` and `tools/build/`.
- **The GPU in this machine is an RTX 3060, not the RTX 2050** the task names (`nvidia-smi`). Frame times are reported for the RTX 3060; the RTX 2050 stays unmeasured.
- **Another Claude session shares this checkout.** It committed the logo and icon (cbe8995, 3b88d98) to this branch before noticing the branch had changed. Those commits stay. Its exe icon work is on the local branch `exe-icon`.

## Design

Full design: `docs/design/phase-9-playable-mine.md`.

- **Where the demo lives:** two new crates in this repo, `tickora-mine` (rules and look) and `coal-mine` (window). Scenario files reach it with `"host": "mine"`; the MCP server's live simulation and the default scenario host stay the arena. Reverse: delete the two crates, `crates/tickora-mcp/src/mine.rs` and the `mine-*` scenarios.
- **Layout:** two parallel mains with crosscuts and panels, the pattern of room-and-pillar plans (Penn State MNG 230, lesson 10.3: https://courses.ems.psu.edu/mng230/book/export/html/899). I searched for a plan of the Chiflón del Diablo at Lota and found none, so the map follows that general pattern and no surveyed mine. Reverse: edit `specs/mine/layout.txt`.
- **Loop:** fixed 60 Hz steps with a cap on steps per frame, as HPL3's main loop does (`research-private/bunker/NOTES.md`, README). The interpolated eye is mine, not checked against HPL3.
- **Numbers:** speeds, noise loudness, sight ranges, fuel and catch distance are my picks, not taken from the Bunker. They are constants in `movement.rs`, `monster.rs` and `power.rs`.
- **The lift needs no power.** Your brief says reaching it wins, so it does. Requiring the generator for the lift would add tension and is a small change in `sim.rs`.
- **The generator makes no noise the monster hears.** Your brief lists only running and the lamp as noise.
- **Walking makes a quiet noise** (3.6 m), so walking right behind the monster is not free. The brief does not ask for it; set `WALK_LOUDNESS` to zero to remove it.
