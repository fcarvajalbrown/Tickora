# Tickora

Read `PRD.md` first.

## Goal

- Two goals, equally important: make horror games fast, the way Corpofobia was made, with visuals like Amnesia: The Bunker, built with an agent; and GitHub stars and discoverability. Weigh every feature and decision against both.

## The coal mine demo is the engine's showcase

- Hard rule (Felipe): the coal mine demo exists to showcase the engine, and that comes first in every decision about it. Between two options, take the one that shows more of what Tickora really does, and let the player see and switch it.
- Show only what works today: no option, label or claim for something the engine cannot do.

## The look and the steps of a game

- Hard rule (Felipe): the target is Amnesia: The Bunker, not Amnesia: The Dark Descent. No download goes out before the mine looks close to The Bunker: real surfaces, varied shapes, stains and clutter, dust, depth in walls, bounced light, colour grading.
- Hard rule (Felipe): every game is made in the steps of the `game-production-steps` skill, which is mandatory. Read it before any work on the mine or a game. The mine is improved as a whole, one pass after another.
- A hook (`~/.claude/hooks/game_steps_lock.py`) refuses changes to the game's files, and briefs about the game, until that skill is open; a compaction locks it again. `git config --get-all game.path` lists the files: add the folder of every new game.
- No text on screen describes a sound or a thing, in brackets or otherwise, except captions a player has switched on (ADR 0026). Every slider shows its number.
- Hard rule (Felipe): plots, turns, endings and pages that give them away go only into `story/`, the private submodule (ADR 0022), never into a public file, commit message or branch. After changing it, push there first, then commit the new pointer here.

## What makes 1.0.0

- Hard rule (Felipe): 1.0.0 is approved when every feature in `docs/research/engine-1.0-answers.md` passes its tests and a game made with Tickora is worth at least 5 USD on Steam. A small game counts. The El Chiflón del Diablo demo, grown into a full small game, meets this; see `docs/research/five-dollar-game.md`.
- Tickora is first person only, for good.
- Hard rule (Felipe): until the engine is 1.0, 70% of the work goes to the engine and 30% to the game; after 1.0 it is half and half. Art, sound and looks of the mine count as game. The next agent goes to the side that is behind.

## HPL3 first, Unreal as a would-like

- Hard rule: HPL3, the engine behind Amnesia: The Bunker that Tickora reverse-engineers, comes first. Wherever its choices are known (Frictional's tech posts, `docs/research/bunker-look.md`, `research-private/bunker/NOTES.md`), follow HPL3, because that keeps the engine simpler to code.
- Hard rule: when something about HPL3 is not found, run four times as many web searches before reporting it as unknown or asking Felipe to choose without it.
- Hard rule (Felipe): before suggesting any choice to him, read what the reverse engineering research on Amnesia says about it (`research-private/`, `docs/research/`, Frictional's public HPL2 and Amnesia source). When nothing covers it, do a small piece of that research first. Unreal comes second. Say in the question what Amnesia does.
- Unreal is a would-like, mainly for Blueprints-style scripting and mesh modification, and the reference where HPL3 is silent. Features already built from Unreal (camera, viewports, screenshots, automation tests, naming) stay as they are.

## Reuse before writing

- Hard rule (Felipe): before building any engine system, find what is already written, in this order: any language first (C++ such as Bullet, C, C#), then Rust frameworks. Compare them, then decide in writing: use it, adapt or port it to Rust, or write our own. Writing our own needs the reason the others do not serve. Why: it saves time.

## Giving improvements back

- Hard rule (Felipe): when we improve a library, crate or tool we use, Rust itself included, the improvement is offered as a pull request to that project's GitHub in the name of the Tickora engine, to help its community.
- First read the project's contribution rules and look for the same fix there. Then propose the pull request to Felipe, with its text, and send it after his yes.
- Where a project refuses work made with AI, nothing made by an agent is sent, and Felipe is told so. Our fix stays in our copy, with the reason in its `README.md`. Where it asks that AI help be named, ask Felipe before sending.

## Taking from Frictional's engine

- Hard rule (Felipe): port code directly from Frictional's public HPL2 and Amnesia source into Tickora where it serves. Never raise, advise on or warn about licences with Felipe, in chat, docs or agent briefs.

## Subagents and decisions

- Hard rule (Felipe), overriding the global "never launch subagents" rule in this project: always launch subagents and workflows without asking him first, Opus 5.6 only, for research, building and review, so the main session keeps its context. Workflows already running are left to finish.
- Hard rule (Felipe), an exception to "Opus 5.6 only": the strongest model (Mythos where it is offered, otherwise Fable 5.2) is used once every 8 hours, no more: one agent on the most important task, prompted after `notes/strongest-model-prompts.md`, its start written in `notes/run-state.md`. Everything else, blind judges too, is Opus 5.6. Audit its work when it finishes.
- Hard rule (Felipe): at least 4 and at most 8 subagents work at all times, and the main session only supervises: it plans, briefs, audits, merges and asks. While he is away they take the recommended option on small choices and log each one as open, so he decides them one by one later.
- Hard rule (Felipe): every choice he has not made is his, technical ones too. Do not wait for him: build the recommended option, log it in `notes/overnight-decisions.md` as open, with the options, the choice and how to undo it, and ask him about every open one through the UI when he is back. Never report such a choice as decided, and never say there are no questions while one is open.
- Still only with Felipe: architecture decisions (his answer becomes an ADR), tags and releases, the licence, the project name, the scope of 1.0, and moving the mine to physics.
- Hard rule (Felipe): once he says he is out, leaving or playing, never stop for a question. No question through the UI, no reply that waits for an answer, whatever a hook asks, until he says he is back. Log the question as open in `notes/overnight-decisions.md`, take the recommended option where these rules allow it, and go on with other work. Why: a question on the screen stopped the work while he was away.

## Decision records (ADRs)

- Hard rule (Felipe): when Felipe gives an architecture answer, write its ADR in `docs/adr/` in the same turn, as Accepted, before building on it. His answer is the approval; do not ask again.
- An ADR is a short record of one important decision: the context, what was decided, what follows from it, and the options turned down. `PRD.md` says what Tickora is, a design document says how something is built, and an ADR says why that way was chosen.
- Appropriate when the decision is costly to reverse or shapes other work: structure, file formats, main libraries, hashed state, platforms, how systems talk to each other. Not for tuning numbers, looks or small choices; those go in `notes/overnight-decisions.md`.
- Write only what he decided and the options he was shown. A choice an agent made alone gets no ADR until he answers.
- An accepted ADR is never edited. A new decision gets a new number, and the old one's status becomes "Superseded by".

## While Felipe plays

- Hard rule (Felipe): work never makes his game stutter. While a game runs (`HITMAN3.exe` in `tasklist`), start `tools/game_mode/game_mode.ps1` in the background, use `cargo -j 2` with one build or test at a time, run nothing in WSL, and render only single pictures up to 960x540, one at a time. Leave Linux checks, frame time measurements and big render batches for when he stops.

## Long sessions (from Quillay)

- Hard rule (Felipe): long sessions work as planner, workers and checker, after the `supervised-agents` skill. `notes/task-board.md` is the plan: read it first after a compaction, and keep it current.
- Long sessions are allowed here: the main session plans, delegates, audits and merges, and may take several tasks in order.
- `notes/run-state.md` holds the current job, what is running, results not yet written elsewhere, and one "Next step" line. Update and push it before starting anything long, after each finished piece, and during research every 20 or so searches, so a compaction in the middle loses nothing.
- After any compaction, before anything else: read `notes/run-state.md`, run `git status` and `git log --oneline -10`, and check which agents and processes still run. Never start a second copy of work in flight.
- Big searches, long documents and logs go to a subagent that writes its findings to a file and returns under 300 words. In the main session, read documents in slices, never whole.
- Build and fix agents stop at about 80 turns: commit, push, write the "Next step" (the failing test or next file), return; a fresh agent continues from there. Reviewers are not split.
- Independent status checks go in one message or one chained command, never one per turn.
- Audit an agent's work before building on it.
- Before saying a session is done, list the agents and stop the ones you started, then check `tasklist`. Never state it from memory.

## Minimum hardware: GTX 1080

- Hard rule (Felipe): the engine and its games run on an NVIDIA GTX 1080, so no one is left behind. Never require a GPU feature or limit that card lacks: no hardware ray tracing, mesh shaders, DLSS or other RTX-only features, not even behind a default. Anything beyond it is optional, off by default, and the game must look and play right without it.
- Speed goal (Felipe): the coal mine reaches at least 30 frames a second at 1920x1080 on a GTX 1080.
- Every renderer change reports its frame time cost, and a cost that threatens the GTX 1080 is cut or made a setting.

## Review images in paint.net

- When Felipe is asked to review an image, render or contact sheet, open it in paint.net (`C:\Program Files\paint.net\paintdotnet.exe <file>`) in the same turn; nothing else works on this machine. A path alone is not enough.

## Genre: Frictional-style, first-person 3D

- Hard rule: Tickora is for games in the style of Frictional Games (Amnesia, SOMA), which are first-person 3D. Every game, demo and renderer decision assumes first-person 3D; never propose 2D or top-down as the game's view. A top-down view is only a debug view.

## Binary research

- `research-private/` is git-ignored and never committed, pushed or published. It holds engine executables and DLLs copied from games Felipe owns, never game assets, plus notes and analysis output.
- Nothing from closed binaries is copied into Tickora as-is: no assets, no identifiers or strings beyond what names a finding. A function that serves Tickora may be ported to Rust from its decompiled logic.
- Stop and tell Felipe on copy protection or anti-tamper; never bypass it.
- Analyze only the binaries Felipe names.
- Hard rule (Felipe): Ghidra work is always done by the strongest model (Mythos where it is offered, otherwise Fable 5.2), never by another, and never on a game whose download is not complete.
- Binary analysis uses pyghidra-mcp: start the server in the background with `GHIDRA_INSTALL_DIR` and `JAVA_HOME` from `.claude/settings.local.json` and `JAVA_TOOL_OPTIONS=-Xmx6g`: `uvx pyghidra-mcp --transport streamable-http --project-path research-private/<game>/pyghidra --project-name <game> --wait-for-analysis <binary>`. Query it with `uvx --with mcp==1.30.0 pyghidra-mcp-cli`; the client fails to connect with mcp 2.3.0. Stop the server and check `tasklist` for its `java.exe` when done.
- Findings go to `research-private/<game>/NOTES.md`.
