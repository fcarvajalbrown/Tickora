# Stick and zoom

Two areas a maker places. A `stick_area` takes a fitting thing and holds it. A `zoom_area` brings the view near.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2 and Amnesia, [`LuxArea_Sticky.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/amnesia/src/game/LuxArea_Sticky.cpp) | A box. A body whose middle is inside and whose name has the wanted words leaves the hand, moves to the middle in `PoseTime`, may turn with the box, and is held without weight. A function, sound and particles for in and out; `CanDetach`. The body that came out has to leave the box before it sticks again | All of it but the particles, which an event can start |
| The same, scripts `StartPlayerLookAt`, `FadePlayerFOVMulTo` | No area for zoom in Amnesia: a script turns the view and narrows it | The two in one, as an area |
| HPL3 and SOMA, [Zoom Area](https://wiki.frictionalgames.com/page/HPL3/Areas/Zoom_Area) | The player uses it and the view centres on it: `ZoomDistance`, `VerticalFOV`, a text, and a function that draws on it | Distance and width of the view. Ours is measured from side to side, as the player's own setting |
| SOMA, [scripts for terminals](https://wiki.frictionalgames.com/page/HPL3/SOMA/Scripting/Scripting_Api/Terminal) | A screen to touch has a mouse pointer that `Terminal_SetShowMouse` shows or hides, `Terminal_SetAllowInteraction`, and callbacks for entering and leaving | The pointer, as a setting of the area |
| The Bunker | Codes open its lockers. No public text was found that says how the view and the hands work there | Nothing |
| Amnesia, `AddUseItemCallback` in its scripts | An item of the inventory used on a named thing runs a function | `item` and `item_used` |
| Unreal, [Set View Target with Blend](https://dev.epicgames.com/documentation/en-us/unreal-engine/BlueprintAPI/Game/Player/SetViewTargetwithBlend) | Moves the view to another camera in a time | The time, slow at both ends |

Both are our own, after Frictional's, on loose things and the hiding spot's camera. No crate and no file format is new.

## Stick

1. A loose thing fits when it is the one in `fits`, or, without that, when its name has the words of `fits_named`.
2. When its middle is in the box it leaves the hand and slides to the middle of the box in `time`. Nothing stops it on the way.
3. There it is solid and does not move. Other things can stand on it.
4. With `lets_out` the player takes it as any loose thing. It has to leave the box before it goes in again. The action `let_out` drops it.
5. Switched off, it takes nothing new and keeps what it has.

A save keeps it in the same tick, and after an update of the game the thing is still in its place.

## Zoom

1. It starts when the player uses it, when he has looked at it for `look_time`, or only by the action `zoom_in`.
2. The view goes to `distance` in front of the box, along its arrow, looks at the middle, and narrows or widens to `view_width`.
3. There he may look `looks_around` to each side. He does not walk.
4. Use takes him back, and so does a walking key with `walking_leaves`, which he has to let go once before. `lasts` and the action `zoom_out` do it too.
5. One that starts by looking waits until he has looked away.

### Using things there

1. He uses what meets the box: triggers with a prompt, levers, wheels, doors, drawers, keys, items, notes, and loose things light enough to lift. Ladders, hiding spots, carts and other zoom areas wait until he is back.
2. With `crosshair` it is what the middle of the view is on, within 3 degrees. Give `looks_around` enough to reach everything.
3. With `pointer` the view stands still, and the mouse or the right stick moves a small square over it, a little short of the edges of the picture. It grows and turns yellow over what he can use.
4. Away from everything, Use takes him back as before.
5. A lever in his hand takes the movement, and the pointer waits. A loose thing follows the pointer, into a stick area for example.
6. Stepping back lets go of a lever. A loose thing comes with him.
7. In the pack, the item named in `item` is used on the area: the pack closes and `item_used` runs. An item that runs a function of its own can ask `is_near`.

His body stays where it stood: a creature sees and finds him there.

## What a level without them pays

Nothing: no component, no hash and no save differs.

## Limits

- What sticks goes through walls on its way: keep the box free.
- A thing that hangs on a rope and is stuck was not tried.
- A stuck thing does not move with a lift, a door or a cart.
- He cannot come near with a thing in his hand.
- What lies behind the box can be used through it when nothing solid is between.
- He hears from where the view is.
- The whole room is drawn while the view is near, with no blur around the middle.

## The sample room

`socket_room` in the starter: a plate on the wall to look at, which shows a box on a block; a crate that goes into the socket on a block and opens the gate; a stone that does not fit. Beside the plate a switchboard is used with the pointer: a lever for the lamp, and a button that has power once the glass fuse is in its holder. It is a blockout.

## Next step

Felipe's answers in `notes/overnight-decisions.md`, "The console, stick and zoom".
