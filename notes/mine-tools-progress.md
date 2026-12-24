# Mine tools: progress

Branch `overnight/mine-tools`, for ROADMAP 9.5, 9.1, 9.6 and 9.7. How to use the bots: `docs/playtests.md`.

## Done

- Playtest runner, statistics and report (`crates/tickora-playtest`), bots as a library (`crates/tickora-mine-mcp/src/bots`).
- The moved careful bot repeated the old result first: 132 wins in 200 seeds. Then it learned to run for a landed cage and to run errands ahead of a hunt, and won 147.
- The 6 runs of 200 that earlier notes call "without fuel" were not dead ends: a can was still in the mine in all 200. All 15 undecided runs were still winnable, most of them chases without an end. The real dead end is found with the `dawdler`: 20 of 200.

## Next step

Give the monster the sound of the generator (`drone` in `tickora-play`'s stalker, a start noise in the mine), then tune until the human bot wins 40% to 70%.
