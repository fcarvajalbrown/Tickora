# Handoff: the playable mine

Read this once. Then delete this file and the "Handoff" section at the top of `CLAUDE.md`, commit and push both, and start.

Work in `C:\Projects\Tickora` on branch `overnight/playable-mine`. Not on `main`: no merge, tag or PR without Felipe.

## State

- In the branch and playable: window, menus, sound, hands, normal maps, new light and fog.
- Finished but NOT in the branch: `overnight/objects` in `../Tickora-objects`. It holds the new rules (powered lift, fuel, wound lamp, light holds the monster back), the coal monster, the lantern, generator, can and cage, the lit catch and the winch bar. It merges without conflicts in a dry run. Its graphics tests were never run, because Felipe was playing Hitman.
- No agent is running.

## Order

1. Ask Felipe whether the graphics card is free. If not, stay light: `nice -n 19`, `-j 1`, no renders, no measuring.
2. In `../Tickora-objects`: tone down the monster's one bright eye at the catch (`crates/tickora-mine/src/creature.rs`), then merge the branch into `overnight/playable-mine`.
3. Check: fmt, clippy, all Rust tests, Python tests, every scenario. Record the mine goldens on Windows and in WSL, and look at each one. Measure 1920x1080 (it was 6 to 7 ms on the RTX 3060). Add the image audits to `docs/research/bunker-audits.md`. Push, then remove the `rules`, `monster` and `objects` worktrees.
4. Launch three Sonnet builders, whose empty worktrees exist. Felipe stopped this launch once, so confirm first:
   - `../Tickora-settings`: a settings menu like an Unreal game's: tabs for Graphics, Display, Audio, Controls and Engine, presets Low to Epic, a switch for each effect the renderer has, frame limit, vsync, and an engine readout with the lit, unlit and wireframe views. Only what works today.
   - `../Tickora-gallery`: package B of `docs/research/chiflon-plan.md`.
   - `../Tickora-speed`: single frames of 70 to 100 ms, and static geometry rebuilt every frame.
5. Then wave 0 of the Chiflón plan (map, exterior opening), and the rest of the plan.

## Commands

- This PC has no MSVC linker: prefix cargo with `bash tools/build/gnu-env.sh`. Linux checks: `tools/build/linux-check.sh`.
- Play: `bash tools/build/gnu-env.sh cargo run --release -p coal-mine`. Agents never open the window without asking.

## Waiting for Felipe

- Should the monster hear the generator? Not built.
- CI does not run on this branch. He runs `gh auth refresh -h github.com -s workflow`, then the branch goes into `branches:` in `.github/workflows/ci.yml`.
- Restore his settings: `Move-Item -Force "$env:USERPROFILE\.claude\settings.json.overnight.bak" "$env:USERPROFILE\.claude\settings.json"`
- Review of `notes/overnight-decisions.md`.
- Nobody has played the game, heard its sound, or run it on a GTX 1080 or the RTX 2050.

Read next: `notes/session-notes.md`, `docs/research/chiflon-plan.md`.
