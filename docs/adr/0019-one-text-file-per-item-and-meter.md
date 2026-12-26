# 0019: One small text file for each item and each meter

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

Items such as keys, fuel and bandages, and meters such as health and fear, need a place where they are described. Amnesia: The Bunker keeps all its items in one file. Materials have one file each (ADR 0016).

## Decision

Each item and each meter has a small text file of its own.

## Consequences

- Two people or two agents can change two items at once without a conflict.
- An item can be copied to another game.
- Comparing and balancing all items needs a view that gathers them.

## Alternatives considered

- One file for all, as The Bunker does: everything in one place to compare and balance, but every change touches the same file.
