# 0017: The game worth 5 USD is made in the editor

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

1.0.0 needs a game made with Tickora that is worth at least 5 USD on Steam. An audit found that the coal mine uses none of the engine's physics, placed objects, scripts, saving or editor (`notes/audit-goals.md`, finding 1). The games of Frictional are built from levels made in its own editor.

## Decision

The game is built from level files in the Tickora editor. Today's coal mine stays as the free demo. Which of the two ideas becomes the game is still open.

## Consequences

- The game proves that the engine works.
- The mine is not moved to physics or to level files for this.
- The game waits for placed objects that are drawn and heard, and for levels that remember.
- The game goes to Steam, with approval for the Steam Deck.

## Alternatives considered

- Move today's mine into the editor and onto physics: one mine that shows everything, after a big rebuild.
- Keep growing the mine as it is: the fastest for new content, but separate code that never shows the engine.
