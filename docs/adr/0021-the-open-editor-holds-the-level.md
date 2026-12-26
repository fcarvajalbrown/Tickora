# 0021: The open editor holds the level that a person and an agent share

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

A person and an agent will change the same level at the same time, each seeing the other's changes. Something has to hold the real level. Amnesia's editor has one author, so it gives no example.

## Decision

While the editor is open, it holds the level. The agent sends its changes to the editor. There is one list of steps, and the agent undoes only its own step, while that step is the last one. With the editor closed, the agent works on the files.

## Consequences

- The person sees the agent's change at once and can take back anything.
- The agent can never take back something the person built on.
- What happens to unsaved work when the editor crashes has to be designed and tested.

## Alternatives considered

- A separate program between both: survives a crash of the editor, but one more thing that has to run and can fail.
- The files on disk: simplest, but unsaved work and the agent's changes would collide.
- The agent undoes its own step at any time: more freedom, but it can break what was done on top.
