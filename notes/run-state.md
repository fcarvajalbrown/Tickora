# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4. All of Felipe's answers are in `docs/research/engine-1.0-answers.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Felipe is asleep. He answered 28 of at most 32 questions; the answers are in `docs/research/engine-1.0-answers.md` (last four sections). He approved publishing the brand branch to `main` tonight once its text matches. Four questions remain for something that comes up.

Next step: `work/trees/merge` at 8fb7c40: all code tests pass, contact shadows are on with a menu switch. Being recorded: mine goldens on Windows (task `b0awrqr7i`) and Linux (`bz81hm088`, copies them into the worktree). Look at each, commit, measure frame time with `effect_cost`, run the full checks, merge `overnight/brand` in (README line 148 must stop saying ambient occlusion is not built), fast-forward `overnight/playable-mine`, then `tools/build/main-when-green.sh`.

Then: switch the project to Rust 1.96 (`1.96-x86_64-pc-windows-gnu` is installed beside the old one; change `RUSTUP_TOOLCHAIN` in `tools/build/gnu-env.sh` and `rust-version` in `Cargo.toml` when the running workflows have finished, never under them); editor steps 6 and on; the four mine tools (hand crank, pickaxe, props, things to throw) after `docs/research/bot-playtests.md` is ready, the last three removed if bots show them unusable; both pitch demos as ready-built games in one ignored folder inside the project with their one-page pitch.

Finished and audited tonight: bot playtest research, ROADMAP and PRD, brand text and research on the backlash against AI. `overnight/brand` (b2acc76) goes to `main` by task `bqmrsu77s` when CI is green; then set the GitHub description and topics from `docs/brand/README.md`.

Running: workflow `wmzj1p5yr` (wf_cb9386b9-f2e), bots, louder generator, hand crank, pickaxe, props, throwing, keep-or-remove test, in `work/trees/mine-tools`.

For Felipe in the morning: should the README say that agents help build Tickora (text in the brand branch's `notes/overnight-decisions.md`); the four questions in `docs/research/bot-playtests.md`.

Felipe's order before leaving: "develop both game ideas the procedural chiflon vs the surreal impossible lighthouse i described and make a demo for both A SIMPLE ENOUGH ONE SO I CAN DECIDE YES THIS ONE. USE FREE TEXTURES SOUNDS WHATEVER YOU WANT GO CRAZY TO CONVINCE ME LIKE YOU ARE A DEVELOPER PITCHING TO A PUBLSIHER". So: two playable demos, `work/trees/pitch-mine` and `work/trees/pitch-lighthouse`, each with a one-page pitch, started once the idea research is back and the mine merge is done.

Running: workflow `wc6xqo4zq` (wf_cf188fb0-bda) builds the mine pitch in `work/trees/pitch-mine` (design, build, art, critic, fix, critic, fix). The same script runs for the lighthouse in `work/trees/pitch-lighthouse`. Both idea documents are written and audited. Workflow `wc89xwtm6` (wf_f8e224e9-481) builds editor steps 1 to 5 in `work/trees/editor` (`overnight/editor`, based on `overnight/merge`); its open choices are in that branch's `notes/overnight-decisions.md`. The draft order of work is `docs/research/roadmap-draft.md`, with 12 questions to ask Felipe when he is ready. `docs/research/five-dollar-game.md` and `chiflon-game-idea.md` are written; the second has 11 questions for Felipe.

Task `bo9tf61mg` runs `tools/game_mode/game_mode.ps1`; see "While Felipe plays" in `CLAUDE.md`.

Also decided: start the editor before the ROADMAP order is settled, and draft that order for him to correct. The El Chiflon game is about 2 hours for 5 to 8 USD; the lighthouse is undecided.

## Then, in order

1. Brand: branch `overnight/brand` (43e3dd9), files and README looked at, images not yet. Look at each image, open them for Felipe with paint.net after asking, then ask his choices: typeface (Barlow Condensed recommended), brand line "The canary goes in first", itch.io images with the game's title, `fonttools`, GitHub description and topics. Fix: the README image text says "built with coding agents"; Felipe wants people and agents alike. Then merge.
2. When Felipe says he is ready: a separate set of questions on the ROADMAP order. Micro steps, three SemVer numbers, versions 1.0.0, 1.5.0, 2.0.0, 3.0.0. Read the `new-project-docs` skill first. The PRD line against an editor must change.
3. Show Felipe the choices agents made alone (`notes/overnight-decisions.md`, last sections) through the UI.

## Running

| What | Where | When it ends |
| --- | --- | --- |
| Workflow `wskp3dalx` (wf_ca2825cc-643): reviews physics steps 1 to 3 (built), then builds and reviews 4 to 6 | `work/trees/solver`, `overnight/solver` | Audit, merge, then steps 7 to 17 in parallel |
| Workflow `w9a4h7a5v` (wf_fc5ec08e-e38): lighthouse demo | `work/trees/pitch-lighthouse` | Audit, look at the pictures, show Felipe |
| Agents: game ideas | `docs/research/chiflon-game-idea.md`, `docs/research/lighthouse-game-idea.md` | Audit, then Felipe decides the open questions |
| FINISHED, not merged: workflow `wwqflg9li` (wf_6fa6a207-840) | `work/trees/dressing`, `work/trees/events` | Audit, merge, re-record mine goldens on Windows and Linux and look at them, full checks, `tools/build/main-when-green.sh` |
| FINISHED, audited: workflow `wpc71r89z`, contact shadows (SSAO) and package | `work/trees/ssao`, `work/trees/package` | Off by default, reviewed, its one finding fixed. Builder measured +0.72 ms at 1080p on the RTX 3060; nobody has repeated it, because the timing lock is held while Felipe plays. When Hitman closes: repeat it, time the first use with ten pipelines, and compare strengths 1 and 3 in the mine |
| Task `bo9tf61mg`: `tools/game_mode/game_mode.ps1` | `work/gpu.lock` | Stop before the session ends |

Felipe removed the approval prompt for agents and workflows.

## Queued, decided by Felipe

- After `dressing` and `events` merge: the monster hears the generator, with a new balance run and new mine goldens.
- After `package` merges: pack files as in UE4, encryption as an option, and a `tickora-new` option that copies the engine into the game's folder. No dependence on GitHub.

## Waiting for Felipe

- Playing the mine and the starter, project name, tags, building `fixed3d`'s C once if a physics result cannot be traced.
