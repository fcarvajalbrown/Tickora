# Steam Deck approval

Decided by Felipe: the paid game gets it (ADR 0017). It is work of 0.29.0 in `ROADMAP.md`.

This is what Valve asks for "Verified", from [Valve's page](https://partner.steamgames.com/doc/steamhardware/compat), and where Tickora stands on `overnight/merge`. All by reading; nothing was tried on a Deck.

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
- **What to do:** a test at 1280x800 that measures the letters, a real controller, then one real Deck. Steam Input and text size come with 0.29.0 and 0.15.0 of `ROADMAP.md`.
