# 0028: The new pieces of the mine go into the project once

- Status: Accepted
- Date: 2026-12-28
- Deciders: Felipe Carvajal Brown

## Context

The new walls, floors, timber and stains of the coal mine are made by the project's own scripts and lie outside it, so whoever downloads the mine or copies the project sees the old walls. They are 56 MB, beside 84 MB of assets in the project. Amnesia ships such pieces as plain files in the game's folder.

## Decision

The pieces go into the project as plain files, one time, when the look of the mine is finished.

## Consequences

- Everyone who downloads the mine or copies the project sees the new mine.
- The project grows by about two thirds. Every later version of the pieces adds to its history, so they wait for the finished look.

## Alternatives considered

- Make them smaller first: a smaller project some days later, and walls that may look worse.
- Only in the download: whoever builds from source sees the old mine.
