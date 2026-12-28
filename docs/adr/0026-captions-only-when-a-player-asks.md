# 0026: Text for sounds appears only when a player asks for it

- Status: Accepted
- Date: 2026-12-28
- Deciders: Felipe Carvajal Brown

## Context

Two decisions met. Version 1.0 has subtitles and captions, and captions are text for sounds, for players who hear badly. The rules of the project also say that no text on screen describes a sound. The Bunker has a switch called Closed Captions, which is off at first.

## Decision

The Subtitles setting keeps its third choice, "Speech and sounds". It is off at first. Text that describes a sound is shown only to a player who has chosen it.

## Consequences

- The rule against text that describes a sound holds for everything a player sees without choosing it.
- Captions stay on the list for 1.0, and a game has to write them for its sounds.

## Alternatives considered

- Never, speech only: the third choice is removed and captions leave the list for 1.0.
