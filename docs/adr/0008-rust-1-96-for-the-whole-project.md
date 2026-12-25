# 0008: Rust 1.96 for the whole project

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

The libraries of the editor need a newer Rust than the engine did.

## Decision

The whole project uses Rust 1.96: engine, editor, games and the starter.

## Consequences

- There is one version to remember.
- People with an older Rust have to update before they build Tickora.
- All tests and reference pictures are checked again with the new version.

## Alternatives considered

- Rust 1.96 for the editor only: nothing that works today would change, but the project would need two versions.
- Waiting: the editor could not have a window.
