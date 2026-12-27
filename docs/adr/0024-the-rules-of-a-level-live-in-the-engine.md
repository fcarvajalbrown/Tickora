# 0024: The rules of a level live in the engine

- Status: Accepted
- Date: 2026-12-27
- Deciders: Felipe Carvajal Brown

## Context

About 2,500 lines that make a level playable (`cellar.rs`, `level.rs`, `things.rs` of the starter) are copied into every new game. So every maker installs Rust and builds, even one who only places things and writes graphs. An editor to unpack and use, mods and custom stories cannot exist that way. Amnesia has one ready program, and a custom story is a folder.

## Decision

The rules that play a level move from the starter into the engine. One ready-made program plays any project folder. Rust stays open to those who want it: a game can still be a crate that changes or adds rules.

## Consequences

- A game made without Rust is a folder: `tickora.json`, levels, graphs, scripts and assets.
- The editor as a zip, the mods folder and custom stories build on this program.
- The hashes of the starter's scenarios stay the same through the move.
- The numbers a maker tunes in `src/tuning.rs` today need a place in a text file.
- A change of the rules reaches every game that takes the new engine, so old games keep the program they were made with.

## Alternatives considered

- The rules stay copied into each game: every maker can change every rule, everybody needs Rust, and there is no ready editor and no mods.
