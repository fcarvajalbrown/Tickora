# PRD: Tickora

## 1. Summary

Tickora is a Rust engine for first-person horror, for people and coding agents. An agent builds and checks a game through its tools. By 1.0.0 a person can also build one by hand in the editor, and both can work on the same project at once. It has a deterministic ECS simulation core, a built-in MCP server, scenario files with assertions, and headless screenshots. Blueprints-style visual scripting comes with the editor. Claude Code is the first-class agent. The engine is open source under GPL-3.0, with a free licence for closed games of small studios and a paid one for larger companies (`LICENSING.md`). It has two goals of equal weight: making horror games fast, the way Corpofobia was made, with visuals like Amnesia: The Bunker, built with an agent; and GitHub stars and discoverability.

## 2. Problem

Felipe works with Unreal Engine and Godot today. Three pains:

- Agents work through GUIs and bridges instead of the engine's own data.
- The iteration loop is slow.
- Closed or aging engines are hard to learn from and extend, which motivated rebuilding.

Evidence that the gap draws attention, from snapshots taken during research (counts vary between sources):

- Unity MCP (CoplayDev): about 13.6k stars.
- Godot MCP (Coding-Solo): about 4k to 4.6k stars.
- Unity-MCP (IvanMurzak): about 3.5k stars.
- Bevy: 42.9k stars. A Bevy discussion argues its ECS already makes it agent-friendly, and others in the thread disagree.
- Godogen drives Godot, Bevy and Babylon.js with Claude Code and Codex, and showed 0 stars when checked.

Why now: agent bridges are drawing stars, coding agents are Felipe's main workflow, and several old engines are open or abandoned.

## 3. Users

Tickora is for people and coding agents alike:

- Solo and indie developers, hobbyists and modders who build with coding agents. Claude Code is the first-class agent.
- People who build by hand in the editor, without an agent and, from 0.18.0, without Rust.
- Players who make mods and custom stories with the same editor.

Main journeys:

- With an agent: the user describes a game, the agent builds it, the engine proves it works through scenario tests, and a human plays it.
- By hand: the user opens the editor, starts from the horror starter or an empty room, places objects, presses Play and packages the game.
- Together: the agent's changes appear live in the open editor, in one undo list. The agent can undo only its own last step.

## 4. Goals and Non-goals

Goals, equally important:
- Make horror games fast, the way Corpofobia was made, with visuals like Amnesia: The Bunker, built with an agent.
- Maximize GitHub stars and discoverability.

Secondary signals: public games built on the engine, and contributors and forks.

Goals for 1.0.0:
- A visual editor, laid out like Unreal's, as comfortable by hand as with an agent.
- Whole games made with Blueprints-style graphs, without Rust. A graph is a text file an agent can edit too.
- The full basics of Unreal Engine 4, listed in `docs/research/engine-1.0-answers.md`.

1.0.0 is reached when every feature on that list passes its tests and a game made with Tickora is worth at least 5 USD on Steam. A small game counts. About a million bot playtests and Felipe's own playtest support that judgement (`docs/research/bot-playtests.md`).

Non-goals:
- Third person, 2D or top-down games. Tickora is first person only, for good.
- Hardware ray tracing, mesh shaders, DLSS or anything else a GTX 1080 lacks, as a requirement.
- Before 2.0.0: multiplayer, cloth, full destruction and a material graph.
- VR in 1.0.0; it may come in a later version.

## 5. Scope and Features

The four MVP features, all built:

- Deterministic simulation core with fixed tick, seeded RNG and input-log replay.
- Built-in MCP server.
- Scenario files with assertions.
- Screenshot capture.

The scope of 1.0.0 is `docs/research/engine-1.0-answers.md`, in the order of `ROADMAP.md`: ready-made objects before Blueprints, and saving early.

Demo hook: an agent builds a small game and proves it, and a person can open the same game and change it by hand.

Genre focus: games in the style of Frictional Games (Amnesia, SOMA): systemic horror where light, noise and scarce resources drive the tension. The first game has one weak weapon, as in Amnesia: The Bunker. Frictional games are first-person 3D, so Tickora targets first-person 3D games and the demo is 3D, never a 2D or top-down substitute. The demo is a first-person survival game in that style, set in a fictional abandoned coal mine inspired by Chile's closed southern mines. It exists to show what the engine really does today.

## 6. Technical Architecture

Decisions:
- Language: Rust.
- Data model: ECS.
- Dependencies: own core, reuse small libraries (math, image, windowing). Felipe approves each dependency before it is added.
- Screenshots: wgpu offscreen. Pixel output may vary across GPUs.
- Agent connection: MCP over stdio.
- Game logic: Rust crates today; scripts on objects from 0.11.0 and Blueprints-style graphs from 0.17.0.
- Rust 1.96 for the whole project; the switch is step 9.4 of `ROADMAP.md`.
- Levels: one text file for each level.
- Play: inside the editor or in its own window.
- License: the engine under GPL-3.0, free for closed games of small studios and paid for larger companies; the starter game under MIT No Attribution; the coal mine and the brand all rights reserved (`LICENSING.md`).
- Platforms for 1.0.0: games and editor on Windows and Linux, games also on Steam Deck.
- Minimum graphics card: NVIDIA GTX 1080. The goal is at least 30 frames a second at 1920x1080 on it. A person with a real card measures it before 0.16.0 ends.

Components: simulation core (ECS, tick, RNG, replay), MCP server, scenario runner, renderer for a window or offscreen, audio, and a window and menu layer for games. Being built: physics and the editor.

Data flow: the agent calls MCP tools over stdio. The engine steps the simulation, evaluates scenarios, and returns state, diffs and frames. In the editor, person and agent change a level through the same commands.

External services: none are needed to build or play a game. Everything is free and open source.

## 7. UX

- **Editor:** Unreal's layout with our own modern design: 3D view, outliner, details, content browser, and a terminal panel where any agent runs. Design in `docs/design/editor.md` on the branch `overnight/editor`.
- **Command line and MCP tools:** everything a person can do in the editor, an agent can do too. Deleting files and changing project settings ask the person first.
- **Games:** title, menus, saves, settings, key remapping and captions come with the engine by 1.0.0.

## 8. Business case

None. Open source only. Success is measured by stars, public games built on the engine, and contributors and forks.

## 9. Risks and Mitigations

- Unproven demand for a new engine. No evidence was found that from-scratch engines gather stars quickly. The bet rests on the agent-native angle. Mitigation: the first public download is 0.10.0, with the mine, and then measure.
- MCP spec and client changes. Mitigation: keep the MCP layer thin and isolated.
- The 1.0.0 list is close to a full engine. Mitigation: thin slices, each version useful alone, and new finds wait for a later version.
- The speed on a GTX 1080 is only estimated so far. Mitigation: every drawing step reports its frame time, and a costly effect is cut or made a setting.
- Solo maintainer burnout. Mitigation: keep the repo small and well tested so contributors can join.
- Closed engine study. Policy, decided by Felipe: study open sources, public documentation and the binaries of games he owns and names. Findings are kept as notes, and a function that serves Tickora may be ported to Rust from its decompiled logic. No assets, identifiers or strings are copied, and copy protection is never bypassed. `CLAUDE.md` holds the working rules.
- GPL code. id Tech 3 and the HPL engines are GPL. Learn from the architecture. Copying code would make this engine GPL.
- Assets. Ship only original or permissively licensed assets. Take-Two sent a DMCA notice against the re3 and reVC projects and later sued their developers, which shows the exposure.
- Legal advice. This document flags legal risk and does not give legal advice. Consult a qualified lawyer before any public release.

## 10. Testing and Acceptance Criteria

1.0.0 is done when the check in section 4 passes. The MVP is done when:
- The same seed and inputs produce identical state, with replay hashes matching on Windows and Linux.
- A headless screenshot works on Windows and Linux.
- One command registers the MCP server in Claude Code.

Test strategy:
- Replay-hash tests.
- Golden screenshots with tolerance.
- Fuzzed input logs.
- CI on Windows and Linux.
- Bot playtests of whole games.
- From 0.11.0, a sample room for each feature that is also its test.

## 11. Phases and Milestones

Thin slices, approved by Felipe: each version ends in something visible, with what others depend on first. Live status is in `ROADMAP.md`, finished versions are in `docs/ROADMAP-HISTORY.md`.

- 0.1.0 to 0.7.0, finished: simulation core, MCP server, scenarios, screenshots, asset pipeline, 3D renderer, audio.
- 0.8.0 to 0.10.0: a mine that looks close to Amnesia: The Bunker, played from start to end, then the first public download, after legal review.
- 0.11.0 to 0.13.0: placed objects drawn and heard, a person and an agent in one level, levels that remember.
- 0.14.0 to 0.18.0: grabbing and throwing, settings and accessibility in every game, glass and mirrors, Blueprints.
- 0.19.0 to 0.28.0: creatures, sound, water and carts, building by hand, file import, cutscenes, lasting projects, the editor download.
- 0.29.0 to 1.0.0: Steam, the finished game and the full engine.

## 12. Open Questions

- Which game proves 1.0.0: El Chiflón del Diablo or the lighthouse.
- Star target, and the timeframe for it.
- Whether console and mobile ports and an asset marketplace are non-goals.
- Whether "an agent builds and proves a game from one prompt in CI" is an acceptance criterion. It is the demo hook but was not chosen as acceptance.
- How the lawyer should handle clean-room separation for a solo developer, and when to engage one.
- The list of reused libraries and their license compatibility.
