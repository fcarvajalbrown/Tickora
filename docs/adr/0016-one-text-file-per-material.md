# 0016: One small text file for each material

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

Materials with metal and roughness are decided (ADR 0011), but not where their settings are kept. This is a file format, so it is costly to change once games use it. Amnesia keeps one `.mat` text file for each material (`docs/design/surfaces.md`, question 1).

## Decision

Each material has a small text file of its own.

## Consequences

- Two people or two agents can change two materials at once without a conflict.
- A material can be copied to another game.
- A project has more files.

## Alternatives considered

- One table for the whole project: fewer files, but every change touches the same one.
