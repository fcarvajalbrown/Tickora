# Mine tools: progress

Branch `overnight/mine-tools`, for ROADMAP 9.5, 9.1, 9.6 and 9.7. How to use the bots, and the last results: `docs/playtests.md`. Choices: the last section of `notes/overnight-decisions.md`.

## Done

- 9.5: the runner, statistics and report (`crates/tickora-playtest`) and the bots (`crates/tickora-mine-mcp/src/bots`). It stops and resumes, the same seeds give the same bytes, and it finds the dead end with no fuel.
- 9.1: the monster hears the generator, and the hunt is retuned. The human-like bot wins 43.0% of 2,000 seeds, before 21.1%.
- 9.6: the hand crank (`tickora_play::crank`, `sim/lift.rs`), its prompt, sound, winch, hand motion, the `hold` input and `mine-crank.json`. No dead end in 5,000 seeds for each of six bots; tables in `docs/playtests.md`.
- 9.7, first tool: the pickaxe (`tickora_play::breach` and `load`, `sim/tools.rs`, `look/tools.rs`, `bots/dig.rs`), its meshes, swing, sounds, prompts, `mine-pickaxe.json` and the `digger` expert. No bot wins more with it.
- 9.7, second tool: timber props (`Collapse` in `tickora-play`, `sim/props.rs`, `bots/shore.rs`), with meshes, hand, sounds, prompts, two scenarios and the `timberman` expert. No bot wins more with them.
- 9.7, third tool: coal lumps (`tickora_play::toss`, `sim/coal.rs`, `bots/bait.rs`), with meshes, hand, sounds, prompt, the G key, a coal count on screen, `mine-coal.json` and the `thrower` expert.
- The runs are in `work/playtests/before`, `after-final`, `silent-final` and `crank-final-*` of the main checkout, which git ignores. The other folders there are trials and can go. For 9.7 they are `tools-final`, `tools-fixed-2`, `pick-t3`, `prop-t2` and `coal-t1`.

## Open

- With all three tools the human-like bot wins 36.3% of 600 seeds, under the 40% to 70% target; with none 44.7%. Digging was fixed after that run and only checked on 200 seeds.
- Goldens to record: `mine/walk-0` to `walk-4` and `mine/monster`. Until then `every_mine_scenario_has_its_expected_outcome` fails on `mine-look-monster` and `mine-look`, and on nothing else.
- No Linux run yet.
- No bot listens between turns of the crank as a person would, so 18% wins without fuel may be low for a person.

## Next step

Run the keep-or-remove test for the three tools with `mine_bot playtest`, and let a person play them.
