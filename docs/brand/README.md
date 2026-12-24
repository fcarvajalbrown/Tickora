# Tickora brand kit

The canary goes in first.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../assets/brand/logo/horizontal-dark.svg">
  <img src="../../assets/brand/logo/horizontal-light.svg" width="500" alt="The horizontal logo: a black canary on a yellow tile, then the word Tickora">
</picture>

## The idea

Miners took canaries underground because the birds felt bad air before people did. In Tickora an agent can go into the game before the player. It steps the simulation, looks at the frame, reads what it sounds like and comes back with a test. The person decides what to do about it, and whether the game is any good. The logo is that bird.

The colours are swapped on purpose: the bird is coal and the tile is canary yellow. It stands on a short perch, alert. The brand is one bright, plain sign in front of very dark pictures, like a warning board at the mouth of a mine.

This connects the bird to how the engine works. It makes no claim about canaries in the mine at Lota.

## The logo

| Version | Use it for | Files in `assets/brand/` |
| --- | --- | --- |
| Tile | Icons, avatars, anywhere small | `tickora.svg`, `icon-512.png`, `icon-192.png` |
| Horizontal | First choice when there is room for the name | `logo/horizontal-light.*`, `logo/horizontal-dark.*` |
| Stacked | Square and narrow spaces | `logo/stacked-light.*`, `logo/stacked-dark.*` |
| Wordmark | Next to a tile that is already in view | `logo/wordmark-light.svg`, `logo/wordmark-dark.svg` |
| One colour | Stamps, engraving, single-ink print, a strip of partner logos | `logo/mark-black.*`, `logo/mark-white.*` |

`light` files go on light backgrounds and `dark` files on dark ones. Only the word changes; the tile is the same on both. SVG is the first choice and needs no font installed.

### Clear space and minimum size

Leave a quarter of the tile's height empty on every side of the logo.

| Version | Smallest on screen | Smallest in print |
| --- | --- | --- |
| Tile | 16 px | 5 mm |
| Horizontal | 92 px wide | 25 mm wide |
| Stacked | 64 px wide | 18 mm wide |
| One colour | 24 px | 7 mm |

The screen sizes were checked by eye on white and on GitHub's dark background. The print sizes are proposals; nothing has been printed.

### Do not

- Redraw the bird, turn it to face left, tilt it or stretch it.
- Change the colours, or put the colour bird on a dark background without its tile. Use `mark-white` there.
- Add a shadow, glow, outline, gradient or texture.
- Set the word in another typeface or in capitals.
- Place the logo over the bright part of a picture, or inside a sentence.
- Put it on a game as if Tickora or the studio had made that game. "Made with Tickora" beside the tile is fine.

## Colours

| Name | Hex | Job |
| --- | --- | --- |
| Canary | `#FFD21F` | The tile, large flat areas, one word to stress |
| Coal | `#1C1B1A` | The bird, text on light, dark backgrounds |
| Beak | `#E8401C` | The beak. Nothing else |
| Wing | `#C98500` | The wing, thin rules |
| Lamp white | `#F5F1E6` | Text on coal, the word in the dark logo |
| Dust | `#6B655A` | Second-level text on light |
| Haze | `#B9B2A2` | Second-level text on coal |

The first four come from the logo. The last three were added for text.

WCAG contrast ratios, printed by `brand_kit.py contrast` and rounded down. Text needs 4.5, large text 3.

| On | Canary | Coal | Beak | Wing | Lamp white | Dust | Haze |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Canary |  | 11.8 | 2.7 | 2.1 | 1.2 | 3.9 | 1.4 |
| Coal | 11.8 |  | 4.2 | 5.6 | 15.2 | 2.9 | 8.1 |
| Beak | 2.7 | 4.2 |  | 1.3 | 3.5 | 1.4 | 1.9 |
| Wing | 2.1 | 5.6 | 1.3 |  | 2.7 | 1.8 | 1.4 |
| Lamp white | 1.2 | 15.2 | 3.5 | 2.7 |  | 5.1 | 1.8 |
| Dust | 3.9 | 2.9 | 1.4 | 1.8 | 5.1 |  | 2.7 |
| Haze | 1.4 | 8.1 | 1.9 | 1.4 | 1.8 | 2.7 |  |

Coal on canary, lamp white on coal and canary on coal are the pairs for text. Canary text on a light background is unreadable at 1.2. Beak and wing are never text on canary.

## Typefaces

| Typeface | Job | Licence |
| --- | --- | --- |
| Barlow Condensed ExtraBold | The wordmark and headlines | SIL Open Font License 1.1, `assets/fonts/barlow-condensed/OFL.txt` |
| Barlow Condensed Medium | Lines under a headline | The same |
| Special Elite | Titles and text inside games: the coal mine's menus and its cover | Apache License 2.0, `assets/fonts/special-elite/LICENSE.txt` |

Barlow Condensed is close to the block letters on the mine's painted sign. Special Elite belongs to the games, so it never sets the engine's name. Sources are in `docs/licences/`.

## Voice

Plain and exact, a little dry. Say what the engine does and link the proof.

| Write | Avoid |
| --- | --- |
| The agent reads the monster's state and exports the run as a test. | Unleash the power of agents. |
| You make the game, play it and judge it. | The agent makes your game. |
| Coding agents help build Tickora. | Handmade. No AI art. AI-powered. |
| No GTX 1080 has been tested yet. | Runs on any hardware. |
| A tunnel, a lamp and something that hears you. | A terrifying, immersive experience. |

- The name is Tickora, with one capital. The game is El Chiflón del Diablo, with its accent.
- The studio is Brøwn Marcó Studios and the credit is "Made by Felipe Carvajal Brown, Brøwn Marcó Studios".
- Say "agent" or "coding agent" and leave product names out.
- Name the person first and what they do, then the agent as a tool beside them. Never hide that agents help build Tickora. The reasons and sources are in [docs/research/ai-backlash.md](../research/ai-backlash.md).
- Name Frictional's games only to say where an idea came from.

Lines ready to use:

- The canary goes in first.
- A Rust engine for first-person horror, for people and coding agents.
- You make the game, play it and judge it. An agent can work beside you.

## Pictures

- Use frames the engine rendered. No concept art, no generated pictures and no retouching. If a frame is staged, the caption says so.
- Dark, with one warm light: the lamp, a stove, a bulb at the end of a tunnel. If it needs brightening to be read, take another frame.
- One subject in each picture, and room for words on one side.
- Text sits on flat canary or on a coal shade that hides the edge of the picture.

## What is in the folder

| File | Size | For |
| --- | --- | --- |
| `favicon.ico`, `favicon.svg`, `favicon-16x16.png`, `favicon-32x32.png`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png` | 16 to 512 | A website |
| `tickora.ico` | 16 to 256 | Windows programs |
| `promo/avatar-512.png` | 512x512 | Profile pictures; safe inside a circle |
| `promo/social-preview.png` | 1280x640 | GitHub's social preview and link cards |
| `promo/readme-header-light.*`, `promo/readme-header-dark.*` | 960x250, PNG at twice that | The top of the README |
| `promo/itch-cover.png` | 630x500 | The coal mine's itch.io page |
| `promo/itch-banner.png` | 960x300 | The same page's banner |
| `promo/video-thumbnail.png` | 1280x720 | Videos about the engine |
| `press/fact-sheet.md`, `press/screens/` | 1920x1080, the starter 960x540 | Press |

For a website:

```html
<link rel="icon" href="/favicon.ico" sizes="32x32">
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
```

`assets/brand/` is about 3.8 MB in all, and half of that is screenshots.

## Building it

The sources are the SVG files in `assets/brand/src/` and the list in `specs/brand.json`. The tool turns their text into outlines, so the finished SVG files need no font.

```
python -I tools/icon/render_icon.py build assets/brand/tickora.svg --out-dir assets/brand
python -I tools/brand/brand_kit.py build
python -I tools/brand/brand_kit.py contrast
python -I tools/brand/brand_kit.py pack --out work/press/tickora-press-kit.zip
```

New screenshots need the demo built first, and a graphics card:

```
cargo build --release -p tickora-mine -p coal-mine -p starter-game --examples --bins
python -I tools/brand/brand_kit.py shoot --bin-dir target/release/examples
```

Run `build` after `shoot`, because the promotional images use the screenshots.

## GitHub page

This is a proposal. Nothing on GitHub has been changed.

Description:

> Rust game engine for first-person 3D horror, for people and coding agents: deterministic replay, scenario tests, headless screenshots, built-in MCP server.

Topics: `game-engine`, `rust`, `gamedev`, `mcp-server`, `coding-agents`, `ecs`, `wgpu`, `horror-game`, `deterministic-simulation`, `survival-horror`.

| Topic | Public repositories | Now on the repository |
| --- | --- | --- |
| `rust` | 201,439 | yes |
| `mcp-server` | 62,296 | yes |
| `gamedev` | 18,756 | yes |
| `coding-agents` | 14,518 | yes |
| `game-engine` | 11,912 | yes |
| `ecs` | 4,622 | yes |
| `wgpu` | 2,191 | no, add |
| `horror-game` | 728 | no, add |
| `deterministic-simulation` | 481 | yes |
| `survival-horror` | 216 | no, add |

These would go: `model-context-protocol`, which repeats `mcp-server`; `hpl3`, with 3 repositories; and `amnesia`, with 25. People looking for the kind of game Tickora makes are more likely to search `horror-game`. The counts were read from GitHub's topic pages.

The social preview is uploaded by hand, in the repository's settings under "Social preview".
