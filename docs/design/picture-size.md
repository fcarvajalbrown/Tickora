# The size of the picture

Decided by Felipe: every pixel of the screen, with a setting to lower it.

## What limited it

| Where | What it was | Now |
| --- | --- | --- |
| `MAX_SIZE`, 2048, in `surface_size` and `check_size` | our own number. The device already asked for all the card allows, 16384 on a GTX 1080 | the side the card allows, `GraphicsDevice::largest_side` |
| The editor's views | `surface_size` too, and egui stretched the picture | the same mend |
| Blurring of bright lamps | steps grow with the height, so at 2160 the nine samples lay 4.5 pixels apart | from 1620 pixels of height the blur starts at an eighth of the size, from 2700 at a twelfth, and so on. The width on the screen stays |
| Film grain | one pixel, so half as large to the eye at 2160 | as many pixels wide as the height holds 1080, rounded |
| Letters | the largest face was 100 pixels, so titles shrank at 2160 | faces of 150 and 200 pixels, 0.7 MB more in the program |

Shade in corners, haze, mirrors and smooth edges measure in shares of the picture or in centimetres and needed nothing. Pictures on surfaces and an agent's screenshots keep 2048.

A picture has at most 7680x4320 pixels in all, `MOST_PIXELS`. A larger window gets a smaller picture of the same shape, stretched. So does a window wider than the card allows.

## The setting

**Resolution scale**, from 100 to 25 percent in steps of 5: in Settings, Display in the mine, and in the settings of every new game. `Display::resolution_scale` in code. The scene is drawn smaller and stretched by the five samples of a Catmull-Rom curve, held between the four nearest pixels so that no bright rim appears. Words and menus are drawn after that, at full size.

The Bunker has the same slider, called Resolution Scale, and a switch that lowers the picture by itself when frames are late, off by default. Unreal has its screen percentage, stretched with [the same curve by default](https://dev.epicgames.com/documentation/en-us/unreal-engine/screen-percentage-with-temporal-upscale-in-unreal-engine).

## What it costs

RTX 3060 at about 1,920 MHz, no build running, new walls on. The two slowest places of the mine, 400 pictures each, twice, the last half counted: `mine_walk_cost look 8 7 270` and `look 17 7 0` with `--size` and `--resolution-scale`. The card is the middle; the sum is card x 1.43 and processor x 1.25, the slowest 1% of the worse run. **No GTX 1080 has run it.**

| Picture | Card, ms | Card of a GTX 1080, ms | Whole frame of a GTX 1080, ms | 30 a second (33.3 ms) |
| --- | --- | --- | --- | --- |
| 1920x1080 | 6.7 | 9.6 | 16.5 | holds |
| 2560x1440 | 11.8 | 16.8 | 26.7 | holds |
| 3840x2160 | 23.8 | 34.1 | 41.2 | about 25 |
| 3840x2160 at 90% | 21.3 | 30.5 | 38.3 | about 27 |
| 3840x2160 at 75% | 15.3 | 21.9 | 31.2 | holds, with little to spare |
| 3840x2160 at 50% | 7.5 | 10.8 | 16.7 | holds |

**With the whole new look and the hunter in view,** at a slower place than those two and with the lantern open, the sum for a GTX 1080 is, in the middle and at the slowest 1%: 17.7 and 20.4 ms at 1920x1080, 24.8 and 26.1 at 2560x1440, 45.7 and 48.4 at 3840x2160, 30.4 and 33.4 at 3840x2160 and 75%. So 75% at 3840x2160 holds 30 a second but for its slowest pictures, by a hair; 70% was not measured. All sizes are in [mine-speed.md](mine-speed.md), "The joined look, measured".

The pictures a frame is drawn into take 50 bytes a pixel by count: about 100 MB at 1920x1080, 415 MB at 3840x2160 and 1.7 GB at 7680x4320.

**Checked:** four views of the mine at 1920x1080 are the same as those of the commit before, pixel for pixel. A view at 3840x2160 shrunk to half differs from the one drawn at 1920x1080 by less than 1 step of 255 on average. `crates/tickora-render/tests/wide.rs` draws odd, tiny, wide and tall pictures, and a device that allows 2048.

## Only a real window can show

- Dragging the window larger and smaller, and full screen, on a screen of 2560 or 3840: sharp, never black.
- The slider while the picture stands behind the menu, and how soft 75% and 50% look.
- The mouse on the menus at 3840.
- A window wider than the card allows, stretched by Windows; and any window on Linux.

## Owed until the computer is free

- The number beside the slider at 2160: `cargo run --release -p coal-mine --example screens -- 2160 work/wide/menus`, then look at `18-tab-display-2160.png`. It read "100%" and touched the bar; now it reads "100", which has not been drawn since.
- The menus and the dream were not timed at 3840: `mine_walk_cost looks --ground dream --size 3840 2160`, with no build running.
