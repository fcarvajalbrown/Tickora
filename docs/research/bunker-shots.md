# Ten pictures to take in The Bunker

Our mine is judged against these. Ten short stops, in the order you meet them. **Only have time for three? Take 4, 5 and 9.** Nothing here tells the story: places are named only as the game's own signs and map name them.

Skip any stop you have passed or that is not calm. A picture from a similar place is still useful. Take two if unsure.

## Before you start

| Setting | Set it to |
| --- | --- |
| Display | 1920x1080, Resolution Scale 100%, Dynamic Resolution off, Horizontal FOV 102 (the default) |
| Graphics | Texture, shadow and particle quality as high as runs smoothly; Flashlight Shadows, SSAO and Bloom on; texture filter AFx16 |
| Graphics, for sharp pictures | Film Grain off, Depth of Field off |
| Gamma | The game's start value, the middle of the slider, for all ten. If you play with another, tell us where the slider stood |
| Crosshair | Options, Game: Hide Crosshair on. It is in the options, not on the new game screen |
| Hints | Same page: Hints off, or wait until the text is gone |

- **Whole interface:** I found no switch that hides all of it. Put away what you hold, except the flashlight when a stop asks for it.
- **Picture key:** F12 is Steam's usual key. Look in Steam, Settings, In Game. There, also turn on the extra uncompressed copy (its name differs between versions) and choose the folder `C:\Projects\Tickora\work\bunker-shots`. It exists, and git ignores it.
- **Without that copy,** Steam keeps a JPG in `C:\Program Files (x86)\Steam\userdata\<your number>\760\remote\1944430`. The JPG is enough for light, less good for sharpness.
- **Flashlight:** F takes it out and puts it away. Holding F charges it. Charge it fully before each picture that uses it.

## The ten stops

Stand still, look straight ahead, not up or down. A metre is one long step. "Ours" is the camera in `specs/mine/look/views.json`.

**1. The trench, at the very start.** Flashlight: none yet. Generator: not there yet.
- Stand 3 m from a side wall and look along the trench, before you walk on.
- In the picture: sandbags or boards on one side, the floor, some sky.
- Ours: `02_mine_mouth`. Shows how dirt, wood and daylight meet.

**2. The Sickroom, where you wake.** Flashlight off. Generator off.
- Stand with your back to a wall and look across the longest side, 5 m or more.
- In the picture: several wooden posts and one thing you can just make out.
- Ours: `09_pillars`, taken once more with our lantern out. Shows how black the game dares to be, and what stays readable.

**3. The Sickroom again.** Flashlight on, you find it close by. Generator off.
- Go back to the same spot and the same view as 2.
- In the picture: the beam on a near post, its shadow behind it, black at both sides.
- Ours: `09_pillars`. Shows how much one beam lights, and how hard the shadows are.

**4. A bare wall, close. MATTERS MOST.** Flashlight on. Generator off.
- Any damaged wall in the hallways after the Sickroom. Stand 2 m away, facing it. If you like, a second one from 1 m, looking along the wall.
- In the picture: only wall and a strip of floor, with the whole round edge of the light.
- Ours: `04_crushed_gallery`, and a new close one of the same wall. Shows the edge of the beam, wall depth, dirt and texture sharpness.

**5. The hallway down to Administration. MATTERS MOST.** Flashlight on. Generator off.
- Stand in the middle, about 1.5 m from each wall if it is wide enough, and look along it.
- In the picture: beams across the roof, both walls, the floor, and the dark end.
- Ours: `04_crushed_gallery`, the first corner we finish. Shows how a plain corridor is made interesting.

**6. A messy spot, in the Officers' Mess Hall or its Kitchen.** Flashlight on. Generator off.
- Wait until the room is quiet. Stand 2 m from a table, shelf or heap.
- In the picture: a group of small things and the empty floor beside it.
- Ours: `05_horse_road`. Shows how many things lie together, and their shadows.

**7. Administration, by the oil lamp.** Flashlight off. Generator off, so before you start it.
- Light the lamp. Stand 3 m from it, with the lamp to one side.
- In the picture: the lamp, the wall behind it, one dark corner.
- Ours: `01_lamp_room`. Shows the colour of warm light and how soon it fades.

**8. The Generator Room.** Flashlight off. Generator on, just started.
- Stand 3 m from the machine, a little to one side.
- In the picture: the whole machine, the floor under it, one lit lamp.
- Ours: `08_machine_room`. Shows metal, oil and rust under a lamp.

**9. The long hallway outside Administration. MATTERS MOST.** Flashlight off. Generator on.
- Stand in the middle, 1.5 m or more from the walls, and look down the longest side.
- In the picture: at least three lamps, and the dark between them.
- Ours: `03_long_haulage`. Shows how far lamps reach, how black the gaps are, and how repetition is hidden.
- Lamps dark? Look for a switch on the wall. This one may come after the first can of fuel has run out; take it whenever the lamps burn.

**10. The corridor in the Officer Quarters.** Flashlight off. Generator on.
- Stand 1 m from one wall and look along it.
- In the picture: boards and planks, a door, one lamp.
- Ours: `06_boarded_road`. Shows light on old wood, and how a second area gets its own face.

**Story given away by the list:** nothing in any of the ten. It does name rooms, that a flashlight and a generator exist, and the order of the first rooms.

**Not covered:** `07_crossroads` and `10_cage`. If the long hallway meets another one, a picture of that corner serves the first. A shut iron gate under the flashlight, from 4 m, serves the second. I found no sure early place for a gate.

## What is checked and what is not

- **Read in the installed game:** the option names, the FOV and gamma start values, the F key, the room names, and where posts, roof beams, planks and lamps stand. The long hallway is about 59 m long with a lamp roughly every 5 m.
- **From guides:** the order of the rooms, and that the flashlight lies in or beside Medical Storage, near the Sickroom ([Central Bunker walkthrough](https://sirusgaming.com/amnesia-the-bunker-central-bunker-walkthrough/), [second guide](https://adventuregamers.com/walkthroughs/amnesia-the-bunker-comprehensive-guide)).
- **From forum posts and guides:** where Steam puts pictures and the uncompressed copy ([Steam forum](https://steamcommunity.com/discussions/forum/1/1644304412654226990), [folder guide](https://flyawaysimulation.com/ask/answers/steam-screenshot-folder-location-change/)).
- **Not checked, nobody has stood there for this list:** the exact view at each stop, whether the space allows each distance, the light in the trench, whether the oil lamp stays lit, whether all ten fit in one hour, your own F12 key, and whether gamma is part of a Steam picture.

## Measuring them later

For us, not for you. Only when no game runs. The pictures stay in `C:\Projects\Tickora\work\bunker-shots`, named `01` to `10`, as `.png` or `.jpg`. Neither they nor the sheet enter the repository.

One command compares the two sets, run from the repository's folder after every pass:

```
python tools/shot_luminance/shot_luminance.py compare --ours C:/Projects/Tickora/work/mine-look/pass-0 --theirs C:/Projects/Tickora/work/bunker-shots --out C:/Projects/Tickora/work/mine-look/pass-0-beside-the-bunker.png
```

It prints a table for each pair and writes one sheet: ours, theirs, then both in grey, all fitted into the same frame without stretching. A picture that is not there is named, and the rest is still compared. An `--out` inside this repository but outside `work` and `target` is refused.

**The numbers only help the eye.** Two pictures of different rooms never give the same numbers, and equal numbers do not make a wall look real. Look at the sheet first, then use the table to say what is wrong.

| Question | Number | How it is read |
| --- | --- | --- |
| Brightness | Middle brightness | Half of the picture is darker than this, 0 to 255 |
| How much is black | Nearly black | Part of the picture below 8 of 255 |
| How much is burnt out | Nearly white | Part of the picture at 248 or more, counted at full size so that small lamps stay in it |
| Contrast | Brightest 5% minus darkest 5% | 0 to 255. Lamps smaller than 5% of the picture do not show here |
| Sharpness | 0 soft, 100 sharp | See below |
| Colour | Warmth | Red against blue in the parts that are not black: above 0 warm, below 0 cool |

- **Sharpness, which and why:** the blur measure of Crete and others (2007, [doi 10.1117/12.702790](https://doi.org/10.1117/12.702790)), in the form of [scikit-image](https://scikit-image.org/docs/stable/auto_examples/filters/plot_blur_effect.html) with its 11 pixels, turned round so that more is sharper: it blurs the picture again and asks how much edge is lost, so a dark picture is not called soft for being dark.
- **Size:** the larger picture of a pair is first shrunk to the height of the smaller. So compare sharpness inside one pair, and between passes only when the sizes stay the same. Take ours at 1920x1080: at 960x540 the fine grain of both is gone.
- **What fools sharpness:** film grain, noise and the blocks of a JPG count as sharp, fog and a view into the distance as soft. Pair 4, both as PNG and from the same distance, is the one to trust.
- **"Close"** in the table means within 5 for brightness, black, sharpness and warmth, 0.5 for white and 10 for contrast. We chose these by hand; no source gives them.

**The pairs** stand in `specs/mine/look/shot_pairs.json`. Besides the ten views of `views.json` it asks for two more of ours, which will be named as missing until somebody takes them with `mine_shot`:

- `09_pillars_dark`: the place and direction of `09_pillars` with the light `dark`.
- `04_crushed_gallery_close`: a wall of that gallery from 2 m, facing it. Its exact place is not chosen yet.

`07_crossroads` and `10_cage` wait for an `11` (a crossing) and a `12` (an iron gate), which are extras.

- **Fair pairs:** same size, same distance, same kind of light. Our game's camera is set to an FOV of 80 and `mine_shot` has its own; check that both mean the same angle as theirs (70 upright, 102 across) before comparing shapes.
- **Pairs that decide:** 5 for the target corner, 9 for lamps and black, 4 for walls. 2 against 3 gives what the flashlight adds.

### Not run yet

The comparison was written while a game was running, so nothing of it has been started. First, when no game runs:

```
python -I -m unittest discover -s tests/tools -p "test_shot_*.py"
```

Then the command above. It needs only what `tools/requirements.txt` lists.
