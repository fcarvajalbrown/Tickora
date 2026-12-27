# 0025: A finished game has loose files, and one pack by choice

- Status: Accepted
- Date: 2026-12-27
- Deciders: Felipe Carvajal Brown

## Context

Version 1.0 asks for a game as "an `.exe` plus pack files, as in UE4", with encryption off unless a developer switches it on. Games ship loose files beside the program today, and a pack format exists that no game reads. Amnesia: The Dark Descent and The Bunker ship loose files, which is how players make custom stories.

## Decision

A finished game has loose files beside its program. A maker can switch on one pack file for the game, and with it encryption.

## Consequences

- Players can read and change the files of a game by default, so custom stories need nothing more.
- The game reads its files the same way from a folder and from a pack.
- Encryption needs a pack. A key inside a program slows a curious person down and does not stop a determined one.

## Alternatives considered

- Always one pack file, as in UE4: tidy, and players cannot change files without extra tools.
- Loose files only, as Amnesia: nothing to build, but it drops the packs and the encryption asked for in 1.0.
