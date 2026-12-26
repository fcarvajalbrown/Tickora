# Task board

How it works: the `supervised-agents` skill. States: ready, working, to check, to build, to merge, done, waiting for Felipe. Branches are `overnight/<name>` unless written.

| Job | Done when | Waits for | Agent and branch | State |
| --- | --- | --- | --- | --- |
| Final code for `main` (eb44377) | Windows debug and release tests, clippy, starter editor, `tickora-new`, Python and Linux release tests pass | Felipe's game to end | main session, `merge` | to build, about 80 of 173 test programs exist |
| README for `main` | Every claim checked against 0a3ce06, then CI green | | Opus, `docs/readme` | working |
| Roadmap draft, pages for the 1.0 choices | `notes/roadmap-draft.md` and `notes/one-point-zero-choices.md` exist | | Opus, `docs/roadmap` | working |
| Real surfaces | Before and after pictures, frame time, tests | builds | Fable, `surfaces` | working, code written |
| Live editing with an agent | An agent's object appears in the open editor, tests | builds | Fable, `live` | working |
| Levels that remember, inventory, notes | Design with the first slices written | | Opus, `levels` | working |
| Editor views, several objects, Esc | Code and tests written | builds | Opus, `views` | working |
| Renderer detail | Tests, goldens, `detail_cost` | check | Opus checker, `detail` | to check |
| Detailed creatures | Models baked, `judge.py` passes, pictures seen | check, detail | Opus checker, `monsters` | to check |
| Placed objects, nine mends, step 18 | Tests on both systems, pictures of `small_room` | check | Opus checker, `objects` | to check |
| Scanned rock and sharper textures | One rock wall baked and seen in the mine | surfaces, builds | `models` | to check |
| Mine: stunned by a falling roof, slider for the view with its number | Tests and bot runs | final code published | | ready |
| New games: plain letters, effects on, lamp settings for bulb and flicker | Starter tests and picture | objects | | ready |
| Box around a lamp, every pixel of large screens | Tests, frame time | detail, surfaces | | ready |
| Build times | Several runs here and on the laptop, table in `docs/` | quiet computer | `tools/build/build_times.py` | to build |
| Amnesia research again | Findings for the open choices | The Bunker installed | | waiting for Felipe |
