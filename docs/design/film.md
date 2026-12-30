# Filming a game

A still picture cannot show what happens in time: a light that changes, a sound that stops, somebody who is no longer where he was. `tools/film` films a scripted run of any game made with Tickora, without a window and without playing a sound, for a person to watch and for an agent to judge.

It needs `ffmpeg` on the PATH and Python with `numpy` and `pillow`.

## Three steps

```
python tools/film/act.py   <program> <acts.json> --out <scenario.json>
python tools/film/film.py  <program> <scenario.json> --out <film.mp4> --sheets
python tools/film/sheets.py <film.mp4> --moments 12.5,34
```

`<program>` is the game's program that answers coding agents and runs scenarios, for the mine `tickora-mine-mcp`. The mine also needs its kit: `export TICKORA_MINE_KIT=<folder>`. A scenario that already exists can be filmed without the first step.

### 1. Play it as a person would: `act.py`

A scenario holds inputs for exact ticks, and one written by hand or by a bot turns its head in a single tick. `act.py` plays the live game from a list of acts, reads after every tick where the player stands, and writes the scenario. Looks start and end slowly, steps bend toward their aim, and the view is never quite still. `tools/film/mine.acts.json` is a whole example.

| Act | What it does |
| --- | --- |
| `{"wait": 1.5}` | Stands for so many seconds |
| `{"walk_to": [x, y]}` | Walks there, in centimetres. Also `pitch`, `within`, `run`, `at_most` in seconds, and `goes_on`, which does not stop at the end |
| `{"step": [forward, right], "seconds": 0.4}` | Steps without turning, back for example |
| `{"turn": [yaw, pitch], "seconds": 1}` | Looks aside by so many degrees |
| `{"face": [x, y, z]}` or `{"face": {"entity": 1, "up": 110}}` | Looks at a place or at somebody |
| `{"press": "lamp"}` or `{"press": {"type": "wind", "on": true}}` | Any input of the game |
| `{"until": {"entity": 1, "near": 1100, "at_most": 12}}` | Waits until somebody is nearer, or `beyond` a distance, or until a `field` `is` a value or is `below` one |

The player is the entity with the `listener` component, number 0 unless `player` says another. Straight lines only: `act.py` finds no way round a wall and stops with the place where the player stuck.

### 2. Film it: `film.py`

- A picture for every second tick, so 30 a second, at 960x540. `--every 1` gives 60, `--size 1920x1080` a larger one.
- The sound is the game's own mix of the same run, sample for sample, from tick 0.
- H.264 and AAC in one MP4. The pictures are joined every 300 and then deleted, so the disk never holds the pictures of more than one part; `--part 100` needs less room and starts the game more often.
- After a stop, the same command goes on from the last picture. A changed scenario, program or option starts again.
- It stops before a part when less than 10 GB are free (`--keep-free`), when a file is there (`--stop-if-file`) or a program runs (`--stop-if-running`).
- The game's text is drawn over the picture, through `"overlay": true` in the screenshot check ([scenarios](../scenarios.md)). A program built before that key is filmed without its text, and the tool says so.

### 3. Read it: `sheets.py`

Agents read pictures, not films. Beside the film it writes:

| File | What it shows |
| --- | --- |
| `<film>.sheet_01.png` and on | A frame each second, the second under each frame |
| `<film>.moment_01.png` and on | 16 frames close around a change, from one second before to two after, single pictures at the change itself |
| `<film>.sound.png` | Small frames, the spectrum and the level over the same time, with numbers at the loud moments |
| `<film>.txt` | The moments, the loud moments and the sounds that start there, how loud the film is, how many pictures are black, and every sound with its seconds |

Without `--moments` the largest changes are found by the shares of dark, middle and bright in each colour, a quarter of a second apart. A turn of the head hardly moves them; a change of light does. Something that moves in the same light is not found this way: name its second.

## How long it takes

Measured on an RTX 3060 at 960x540, 30 pictures a second:

| Game | Film | Time |
| --- | --- | --- |
| One small room, a program from before the overlay key | 63.5 s, 1,905 pictures | 365 s |
| The mine | a part of 100 pictures, with about 15 s to start the game | 42 to 50 s |

With `overlay` the surfaces stay on the graphics card from one picture to the next. Without it every picture loads them again, which took the mine 1.9 s a picture.

## What a film does not say

- Whether it frightens. It shows what happens and when, to somebody who does not hold the mouse.
- How fast the game runs. The film always has 30 pictures a second.
- The pause menu and the settings, which belong to the window.
