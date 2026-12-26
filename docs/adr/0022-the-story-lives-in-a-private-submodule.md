# 0022: The story of the games lives in a private submodule

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

Tickora is public, and the game to be sold is made beside it. The plot, its turn and the pages that give it away stood on public branches, where a buyer could find them.

## Decision

The story pages live in the private repository `Tickora-story`, linked in Tickora as the submodule `story`. Its entry in `.gitmodules` has `update = none`, so that Cargo skips it when a new game takes the engine from GitHub. Public work branches that carry the pages are deleted after a full copy is kept, and the engine goes to `main` without them in its history.

## Consequences

- No page, test, commit message or picture in the public repository tells the story. Pages may point to `story/...`.
- Everybody can see that the private repository exists, not what is in it.
- A plain clone has an empty `story` folder, and nothing in the engine may need it. Who has access runs `git submodule update --init --checkout story`.
- GitHub can keep deleted commits for a while for those who know their exact address.

## Alternatives considered

- Keep the story public, as part of how a game is made.
- The same private repository, with the public branches left as they are.
- A private repository that Tickora does not mention.
