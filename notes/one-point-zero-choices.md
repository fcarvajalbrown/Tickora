# What stays in 1.0 and what moves after it

For Felipe, one choice at a time. Nothing here is decided. Sizes are estimates, set beside something already built. "Amnesia's engine" is HPL2, whose code is public, and HPL3, which is known only from Frictional's pages.

## 1. The car

- **What:** a car with four wheels, suspension and steering that the player drives.
- **You get:** a drive between places. Carts and trolleys are a separate line and stay.
- **Amnesia:** no car in HPL2's code. For HPL3, four searches found none.
- **Size:** bigger than controllers with key changing (about 1,200 lines). Our physics left the wheel joint out, so it starts there.
- **Without it:** nothing else waits. **Recommended: after 1.0.** A mine and a lighthouse have no road.

## 2. Outdoor ground and plants

- **What:** shape hills with a brush, paint them, scatter grass and bushes.
- **You get:** a yard, a coast or a path outside. Without it, outside is built from placed models, as the mine's yard is.
- **Amnesia:** yes in HPL3: ground, and [areas that fill with plants](https://frictionalgames.blogspot.com/2011/01/tech-feature-undergrowth.html). None found in HPL2's code.
- **Size:** two or three times the terminal panel (about 3,300 lines): brush, drawing, plants and the ground's physics in a level.
- **Without it:** nothing else waits. **Recommended: after 1.0,** unless your game needs a walk outside.

## 3. Git panel

- **What:** buttons in the editor to save a version of the project, compare and go back.
- **You get:** a way back after a mistake, without learning Git.
- **Amnesia:** no; none in HPL2's editors or on HPL3's editor page.
- **Size:** about the terminal panel or less, because Git does the work.
- **Without it:** the terminal panel already runs Git, and automatic backups are a separate line that stays. **Recommended: after 1.0.**

## 4. Steam Workshop

- **What:** players share their own stories through Steam and install them with one click.
- **You get:** more to play after the end, made by others.
- **Amnesia:** yes. The Dark Descent [got it 13 years after release](https://www.pcgamer.com/after-13-years-amnesia-the-dark-descent-has-gotten-steam-workshop-support-out-of-nowhere), so it can come late.
- **Size:** about the packaging command (370 lines) and a menu page. It first needs the mods folder, and a game on Steam.
- **Without it:** stories are copied into the mods folder by hand. **Recommended: after 1.0,** and keep the mods folder in it.

## 5. Plugins

- **What:** a folder where others add new panels and object kinds to the editor.
- **You get:** tools from other people, without changing the engine.
- **Amnesia:** not found for its editors. Its games are extended with scripts.
- **Size:** small in code, large in promises: what a plugin uses may not change any more.
- **Without it:** a project already has its own kinds in files, and scripts. **Recommended: after 1.0,** when the inside of the editor has settled.

## 6. Modelling tools

- **What:** make a model's texture layout automatically and move its origin, inside the editor. Walls with holes cut in them are a separate line and stay.
- **You get:** SketchUp models that take textures without opening Blender.
- **Amnesia:** no. Its editors have simple shapes and place models made in other programs.
- **Size:** about the light baker (about 1,100 lines) and a panel.
- **Without it:** SketchUp models may need one step in Blender. **Recommended: after 1.0,** but it is the closest call, because you use SketchUp.

## 7. Rare file types

- **What:** drop in PSD, KRA, EXR, HDR, TIFF, TGA, WebP, BMP and AIFF files.
- **You get:** no saving as PNG or WAV first. PNG, JPEG, WAV, OGG, MP3, FLAC, GLB and glTF work today.
- **Amnesia:** some: HPL2's code reads TIFF, TGA, BMP and DDS pictures. No PSD, KRA or EXR was found in it.
- **Size:** each is small beside today's model reader (725 lines); PSD and KRA are the largest.
- **Without it:** one "save as" for each file. **Recommended: after 1.0.** FBX, OBJ, `.blend` and fonts are not in this choice and stay.

## 8. Signed programs

- **What:** a digital signature, so that Windows knows who made the program.
- **You get:** fewer people stopped by "Windows protected your PC" when they download the editor or the mine.
- **Amnesia:** not checked. It is about the download, not the engine.
- **Size:** little code, but it depends on others. The free service in our plan has [conditions](https://signpath.org/terms) that Tickora may not meet; they are listed in `docs/research/engine-1.0-answers.md`.
- **Without it:** people click "Run anyway". **Recommended: after 1.0,** and do not let 1.0 wait for someone else's answer.

## Steam Deck approval

Already decided: the paid game gets it. This is what Valve asks for "Verified", from [Valve's page](https://partner.steamgames.com/doc/steamhardware/compat), and where Tickora stands on `overnight/merge`. All by reading; nothing was tried on a Deck.

| Valve asks | Tickora |
| --- | --- |
| Everything can be reached with the Deck's controls, with no setting to change first | Built in the mine and the starter. No real controller has been tried. `rooms` has no controller play |
| The screen shows the buttons of the device in use, never keys while a controller is used | Built: prompts change to Xbox or PlayStation names. Not checked on every screen |
| Steam Input (recommended, not required) | Lacks |
| Text entry opens a keyboard on the screen | Nothing in the mine or the starter was found that asks for text |
| Runs at a resolution of the Deck, best 1280x800 | The window takes the screen's size and menus scale. Tests use 1280x720, none 1280x800 |
| Smallest letter at least 9 pixels high at 1280x800; 12 advised | Met by calculation: normal small text has a lower-case x of 15 pixels, the engine's readout 11. A line that does not fit is drawn smaller, so it has to be measured |
| Text size the player can change (advised) | Lacks |
| 30 frames a second at 1280x800 with the first settings | Not measured |
| No warning that the system or graphics card is not supported | None found |
| A launcher obeys the same rules | There is no launcher |
| Runs on SteamOS; a Linux build is tested first, then the Windows one through Proton | There are Linux packages with sound and controllers. Never tried on SteamOS |

- Valve does not review demos, except in rare cases. So the review is for the paid game, not for the mine as a free demo.
- The game must first pass Valve's normal build review. The review is asked for on the game's Steamworks page, and Valve aims to answer in about a week.
- A game that is Verified on the Deck is also Verified on the Steam Machine.
- **What to do:** a test at 1280x800 that measures the letters, a real controller, then one real Deck. Steam Input and text size come with 0.29.0 and 0.15.0 of `notes/roadmap-draft.md`.
