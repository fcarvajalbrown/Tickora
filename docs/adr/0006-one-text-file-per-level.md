# 0006: One file for each level

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

The editor and the agent both change levels, and the files live in git. Unreal 5 keeps one file for each object, and HPL3 one for each type of object. The format is described in `docs/design/editor.md`.

## Decision

A level is saved as one file.

## Consequences

- A level is easy to copy, back up and read in git, and an agent reads a room in one go.
- Two people who edit the same level at the same time have to merge their changes.

## Alternatives considered

- One file for each type of object, as HPL3 does: fewer clashes, more files to keep together.
- One file for each object, as newer Unreal does: the fewest clashes, but thousands of small files.
