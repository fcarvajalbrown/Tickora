# 0011: Materials with metal and roughness

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

Materials follow Frictional's older style: colour, bumps and shine. Nearly every texture site and artist delivers metal and roughness today.

## Decision

Materials are PBR, with metal and roughness. In 1.0.0 they are made with textures and sliders. A basic material graph comes in 2.0.0.

## Consequences

- Downloaded textures work without conversion.
- The look of everything made so far changes, so its pictures are checked again.

## Alternatives considered

- Keep Frictional's style: it matches The Bunker and costs nothing, but downloaded textures must be converted.
- Support both: more work in the lighting code and more to test.
- A full material graph in 1.0.0: still a large job.
