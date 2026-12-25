# 0005: A visual editor is part of 1.0.0

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

Tickora began as an engine driven by a coding agent, with a visual editor named as a non-goal. 1.0.0 now means the full basics of Unreal Engine 4 for the engine, and those include an editor (`docs/research/engine-1.0-answers.md`).

## Decision

1.0.0 includes a visual editor. It is built for a person working with an agent, and is as comfortable by hand as UE4's. It takes UE4's layout with our own modern design, closer to UE5's style. Play runs inside the editor and in a separate window. The agent's changes appear live, one undo list covers person and agent, and the agent undoes only its own last step. Deleting files and changing project settings ask the person first.

## Consequences

- People can make a game by hand, without an agent, and later without Rust.
- The editor is a large part of the work before 1.0.0, in ROADMAP releases of its own.
- Every change to a project goes through one list of commands, shared by the panels and the agent's tools.

## Alternatives considered

- Play only inside the editor, or only in its own window: both were wanted, as in Unreal.
- An agent that can undo any step: it could take back a person's work by mistake.
