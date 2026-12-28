# Lamp box: a box around the lamp that its light cannot leave

Only the nearest lamps cast shadows, so every other lamp shines through walls into the next room. A lamp box stops that without a shadow map. It serves pass 9 of a level, final light.

## How others do it

| Who | What | Edge | Turned |
| --- | --- | --- | --- |
| The Bunker (HPL3), read from its shader and level files | A box placed in the level on its own, and each lamp may name one. Every pixel is tested against it. A box can also be turned round, so that its lamp lights only what is outside | Hard | On its own, never with the lamp. 24 of its 25 boxes lie along the level, one is turned by 90 degrees |
| Penumbra (HPL1), public source | A switch on the lamp: it lights only the room it is in, by the rooms the level is cut into | Hard, at the doorway | Rooms, not boxes |
| Amnesia: The Dark Descent (HPL2), public source | Nothing: neither the switch nor the box | | |
| Unreal | Channels: a lamp and a mesh that share none do not meet. A wall that two rooms share, or a floor that runs through a door, cannot be told apart | Hard, at the edge of a mesh | |

The Bunker uses it seldom: 37 of about 1,190 lights have one, 31 of them kept inside and 6 kept out, and 17 of the 37 also cast shadows. Up to five lights share a box. Most boxes are generous, 5 to 25 metres a side, laid over a room and not measured to it. The box touches lamps only. Fog and the glow in the air are separate things there, laid by hand, so nothing is cut by it.

## What Tickora takes, and why

- **A box, tested at each pixel, along the level and turned by a number of its own.** As in The Bunker. A ceiling lamp points down, so a box turned with the lamp would lie on its side.
- **On the lamp, not beside it.** Felipe's answer is a box around the lamp. It moves with its lamp, and there is no link that can break. The price: two lamps of one room each carry a box.
- **A soft edge, unlike The Bunker.** The light fades to nothing over the last `box_fade` centimetres inside the box. A hard edge shows as a line on the floor of a doorway. The fade lies inside, so "cannot leave" is true to the centimetre.
- **The glow in the air stops too.** The Bunker has no beam that belongs to a lamp; ours does, and a beam that ends at a wall while its light does not would show the trick. Fog is not light and is not touched.
- **Not taken: the box that keeps light out.** 6 lights in one level of the game. It can be added as one more setting.

## In the level file

```json
{ "id": "point_light-wk49", "kind": "point_light", "at": [210, 190, 190],
  "set": { "in_box": true, "box_size": [440, 430, 290], "box_offset": [-10, 5, -65], "box_fade": 10 } }
```

| Setting | Default | What it says |
| --- | --- | --- |
| `in_box` | false | The box counts. Off, the other four do nothing, so before and after is one tick |
| `box_size` | 600, 600, 300 cm | Full size, along the level |
| `box_offset` | 0, 0, 0 | Its middle, counted from the lamp along the level |
| `box_turn` | 0 degrees | Its yaw. The lamp's own rotation does not turn it |
| `box_fade` | 20 cm | Width inside its sides over which the light goes out. 0 is a hard edge |

Both kinds of light have them. A level that sets none is the same file, with the same state hash. The names are open for Felipe, in `notes/overnight-decisions.md`.

**How to lay one.** Put each side in the middle of a wall or beyond it, and keep `box_fade` under the part of the box that is inside the wall: a side flush with the plaster would darken the plaster. In a doorway the light goes out within the thickness of the wall. A lamp whose light should fall through a door onto the next floor needs shadows, not a box, or a box that reaches past the door.

**In the editor** `in_box` is in Details, and the other four show once it is on, the box is outlined while its lamp is selected, and the *Size* tool pulls its sides. It is moved by `box_offset`, not by a handle. An agent sets the same five by the tools it has for every setting.

**A creature** does not see a player as lit by a lamp whose box he stands outside. That is worked out in whole numbers in `tickora-objects/src/lamp.rs`, and only for lamps with a box.

## Beside a light box

| | Lamp box | `light_box` (on `overnight/bake-light`) |
| --- | --- | --- |
| What | Five settings of a lamp | An object placed in a level |
| Does | Keeps one lamp's light in | Catches the light a room's walls throw back, and gives it to what stands in the room |
| Its words | `box_size`, `box_offset`, `box_turn`, `box_fade` | `size`, `offset`, `bevel` |

They work together: the bake asks each lamp for its light through the lamp's box, so a boxed lamp throws no bounced light into the next room. When the two branches meet, the five settings belong in the list of what makes a bake old.

## In the renderer

- `LampBox` in `lamp_box.rs`, as `kept_in` of `PointLight` and `SpotLight`. The box is a factor on the lamp's falloff, so it reaches surfaces, layers, stains, skin, highlights and mirrors; the haze is also cut to the box before its steps are laid, so they are finer in it.
- Before anything is drawn, a lamp whose box is out of view, or wholly behind a wall that hides, leaves the picture with its shadow map. In a level it also leaves its place, and its shadow, to another lamp: in the editor among 16, in a game made from the starter among 12 and two shadows. `Lens::may_see_light_kept_in` answers for both. A picture an agent takes without a size counts every lamp, because its eye may stand elsewhere.
- Only what touches the box or the way from the lamp to it is drawn into the lamp's shadow map.
- A picture with no box uses the shaders it always had, to the letter. The first try put a test into those shaders: 7 of 59 pictures then differed by 1 in one or two pixels, and the slowest place of the mine lost 0.3 ms. So a picture with a box has shaders of its own, made at the first one, or while loading when the scene given to `preload` holds a box.

## Measured

RTX 3060, 1920x1080. For a GTX 1080, card times are multiplied by 1.43 ([mine-speed.md](mine-speed.md)).

| Two rooms, `lamp_box --cost 600`, whole frame | RTX 3060, ms | GTX 1080, ms |
| --- | --- | --- |
| No lamp | 0.70 | 1.0 |
| One lamp | 1.03 | 1.5 |
| One lamp in a box | 1.11 | 1.6 |
| Twenty lamps | 3.29 | 4.7 |
| Twenty, a box each | 2.80 | 4.0 |
| Twenty, each box round the whole house | 4.93 | 7.1 |
| Twenty, boxes out of view | 0.71 | 1.0 |

A box costs about 0.09 ms for a lamp that fills the screen, and pays for itself once it leaves out half of it.

| Row 7.6, column 7, 305 degrees, with the kit, card, middle of 150 | ms |
| --- | --- |
| Before this change | 9.71 to 9.84 |
| After, no box | 9.72 to 9.83 |
| After, every bulb, fill and glow in a box just wider than its reach | 7.20 to 7.23, the same picture in every pixel |

The last row is worth more than the box: 2.5 ms came back because a point light with a box is left out where it does not reach. Without one the shader works out its highlight at every pixel, however far. That is mended since for every lamp, with the same pictures ([light-reach.md](light-reach.md)), so the time without a box is now 7.16 ms and a box round every light costs 0.13 ms there.

**Building the shaders**, each time with shaders the driver had never seen, RTX 3060, DX12, a view of the mine. `Renderer::new` and the first picture together, three runs each:

| | ms |
| --- | --- |
| Before this change | 9,010 to 11,390 |
| After, no box | 7,810 to 13,090, the same 12 pipelines in the first picture |
| First picture with a box, when `preload` had none | 4,790 and 5,820 more, 7 pipelines |

So a level without a box starts as before, and the shaders of the first box take about five seconds. A driver that knows them does not help: most of the time goes before them. That is why they are built while the game loads.

## Told ahead

A level tells the renderer of its boxes by itself, so `preload` builds their shaders before the first picture, also when no box is in it.

| Path | How the renderer knows |
| --- | --- |
| A level that is loaded, Play in the editor, a saved game | `Source::empty_scene` sets `Scene3::lamp_boxes_ahead` when a lamp of the level is in a box, lit or not, in view or not |
| A lamp a script lights later | the same; a script cannot put a lamp in a box, only light one that is |
| A level reached by an exit | the starter game's `preload` puts what every other level needs into `Scene3::levels_ahead`, with or without a box: its contact shadows, layers, stains, depth in walls and the bias of its shadows |
| The view of the editor | the same flag, at the first picture of a level with a box. A person who makes the first box waits once, and the view says so first |
| A first box made in the editor while the game plays there | nothing: that game stops once, for the same few seconds |

A game with a box anywhere pays those seconds at its start. The shaders of the air are always among them, though a level without fog does not need them, because a lamp with a glow may be lit later. A game not made from the starter that has exits must fill `levels_ahead` itself, with `Scene3::needs` of each level.

59 pictures of the mine and the dream, drawn before and after, are the same files.

## In the mine

The bulbs reach 5 m, the rock between two roads is 3 m thick, and only bulbs the player can see are lit, so little shines through today. `mine_shot --lamp-box ROW COLUMN TOP LEFT BOTTOM RIGHT` draws one bulb with a box; nothing in the mine has one. In the starter the workshop shows it: each of its two lamps lights the other room through the wall (`boxed_workshop`).

## What it does not do

- It does not know walls. A room that is not a box gets a box that fits badly.
- It does not tell of itself in a scene made by hand: without `lamp_boxes_ahead`, and with no box in the scene `preload` gets, the first box stops the game for about five seconds.
