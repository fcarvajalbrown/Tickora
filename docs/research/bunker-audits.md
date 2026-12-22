# Image audits against Amnesia: The Bunker

One entry per big change: the same views before and after, beside the closest frames of the game's official videos and screenshots (studied locally, not committed), with a verdict and comments. The comparison that started this is `bunker-comparison.md`.

## Normal maps, mipmaps and filtered sampling

- Looked at: 12 standard views from `mine_shot` before and after; `start_lamp` beside store screenshot 4, `tunnel_power` beside the gameplay demo at 240 s, `monster_4m` beside the demo at 372 s; the raked wall of `tunnel_power` and the lift enlarged three times.
- Better: raked walls and ceiling gain relief, the blocky pixels up close are gone, and so is the sparkle on the far floor.
- Checked: dark specks low on the raked wall. Enlarged, they follow the cracks of the rock and come from relief turned away from a grazing lamp. The orientation tests cover plain, mirrored and rotated surfaces.
- Worse: distant gravel is now smooth and has little character. Walls lit head-on hardly change.
- Still far from the reference: the beam is wide and bright, the timber is orange, the air is clean, and the monster has no surface detail.
- Cost: about 0.3 to 0.5 ms more per frame at 1280x720 on the RTX 3060, measured while other builds shared the GPU.
- Verdict: accepted.
