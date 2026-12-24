# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4. All of Felipe's answers are in `docs/research/engine-1.0-answers.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Next step: finish `docs/research/five-dollar-game.md` (what a 5 USD horror game on Steam has: length, content, reviews, page), compare it with the mine demo, then ask Felipe through the UI: the size of the El Chiflón game, and whether the lighthouse chapter follows it. Decided: 1.0.0 needs a game worth 5 USD on Steam, El Chiflón counts; first person only, for good.

## Then, in order

1. Brand: branch `overnight/brand` (43e3dd9), files and README looked at, images not yet. Look at each image, open them for Felipe with paint.net after asking, then ask his choices: typeface (Barlow Condensed recommended), brand line "The canary goes in first", itch.io images with the game's title, `fonttools`, GitHub description and topics. Fix: the README image text says "built with coding agents"; Felipe wants people and agents alike. Then merge.
2. When Felipe says he is ready: a separate set of questions on the ROADMAP order. Micro steps, three SemVer numbers, versions 1.0.0, 1.5.0, 2.0.0, 3.0.0. Read the `new-project-docs` skill first. The PRD line against an editor must change.
3. Show Felipe the choices agents made alone (`notes/overnight-decisions.md`, last sections) through the UI.

## Running

| What | Where | When it ends |
| --- | --- | --- |
| Agent: physics steps 1 to 3 (numbers done) | `work/trees/solver`, `overnight/solver` | Audit diff, rerun tests, merge, then steps 4 to 6 one by one, then 7 to 17 in parallel |
| Workflow `wwqflg9li` (wf_6fa6a207-840) | `work/trees/dressing`, `work/trees/events` | Audit, merge, re-record mine goldens on Windows and Linux and look at them, full checks, `tools/build/main-when-green.sh` |
| Workflow `wpc71r89z` (wf_2ccd8479-05a) | `work/trees/ssao`, `work/trees/package` | Same |
| Task `bletcnanh`: `tools/game_mode/game_mode.ps1` | `work/gpu.lock` | Stop before the session ends |

Launching an agent or workflow now asks Felipe for approval: say in chat what and why first.

## Queued, decided by Felipe

- After `dressing` and `events` merge: the monster hears the generator, with a new balance run and new mine goldens.
- After `package` merges: pack files as in UE4, encryption as an option, and a `tickora-new` option that copies the engine into the game's folder. No dependence on GitHub.

## Waiting for Felipe

- Playing the mine and the starter, project name, tags, building `fixed3d`'s C once if a physics result cannot be traced.
