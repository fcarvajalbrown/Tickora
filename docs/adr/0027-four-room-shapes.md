# 0027: Rooms can be made from four simple shapes, and a shape can be a hole

- Status: Accepted
- Date: 2026-12-28
- Deciders: Felipe Carvajal Brown

## Context

Version 1.0 asks for walls with holes. The names of the shapes are written into level files, so changing them later means converting levels. The Bunker builds its rooms from about 11,500 finished pieces, its only simple shape is a flat plane, and it cuts nothing.

## Decision

A maker places a box, a wedge, stairs or a cylinder. Each is a kind of its own with its own line in the Add menu. A shape can be marked as a hole, and it cuts the shapes it reaches.

## Consequences

- A room can be walked through before any model exists. The shapes serve the rough first version of a level; final rooms still use models, as in Amnesia.
- The four names are part of the level format.

## Alternatives considered

- One kind named shape, with its form as a setting: fewer names, but each form shows settings it does not use.
- Only a flat plane, as in Amnesia: simplest, but walls with holes would leave 1.0.
- Not now: it waits for its turn in the roadmap.
