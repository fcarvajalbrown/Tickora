# Mine tools: progress

Branch `overnight/mine-tools`, for ROADMAP 9.5, 9.1, 9.6 and 9.7. How to use the bots, and the last results: `docs/playtests.md`. Choices: the last section of `notes/overnight-decisions.md`.

## Done

- 9.5: the runner, statistics and report (`crates/tickora-playtest`) and the bots (`crates/tickora-mine-mcp/src/bots`). It stops and resumes, the same seeds give the same bytes, and it finds the dead end with no fuel.
- 9.1: the monster hears the generator, and the hunt is retuned. The human-like bot wins 43.0% of 2,000 seeds, before 21.1%.
- The runs are in `work/playtests/before`, `after-final` and `silent-final` of the main checkout, which git ignores. The other folders there are trials and can go.

## Open

- Goldens to record: `mine/walk-0` to `walk-4` and `mine/monster`. Until then `every_mine_scenario_has_its_expected_outcome` fails on `mine-look-monster` and `mine-look`, and on nothing else.
- No Linux run yet.
- The bots know no new tools. Each new tool needs a variant of `Tool` in `bots/mod.rs`, a rule in `bots/plan.rs` or `navigate.rs`, an expert, and `stranded` in `bots/tally.rs` must learn that the crank is a way out.

## Next step

Build the hand crank (9.6): a generic crank in `tickora-play`, its numbers in the mine, and the bots' rule for it; then play 10,000 seeds and expect no `dead end`, the `dawdler` included.
