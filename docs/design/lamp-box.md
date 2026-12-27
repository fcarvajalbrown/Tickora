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

