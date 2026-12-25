# 0009: Blueprints are a text file that is the graph itself

- Status: Accepted, except that a script language comes after 1.0: superseded by 0015
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

Game logic is Rust code today. 1.0.0 needs Blueprints that a person draws and an agent can edit, compare and test. UE4 stores them as binary files, which agents handle badly. The full list of what they do is in `docs/research/engine-1.0-answers.md`.

## Decision

A Blueprint is saved as a text file that is the graph itself, with the positions of the boxes in their own section. Nothing is translated to code. Blueprints are as powerful as UE4's: whole objects and logic, enough for a full game without Rust.

## Consequences

- Person and agent work on the same file, and nothing is lost between two forms.
- Moving a box never mixes with a change of logic.
- The graph is run as it is, so its speed has to be measured against Rust.
- A script language comes after 1.0.

## Alternatives considered

- A graph that turns into Rust code: the fastest to run, but every change needs a build, and edits to the Rust cannot go back into the graph.
- Graphs for people and Rust for the agent: neither can easily change the other's work.
- A binary file with a text export, as in UE4: the agent would work through export and import.
