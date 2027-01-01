# Stick and zoom

Two areas a maker places. A `stick_area` takes a fitting thing and holds it. A `zoom_area` brings the view near.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2 and Amnesia, [`LuxArea_Sticky.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/amnesia/src/game/LuxArea_Sticky.cpp) | A box. A body whose middle is inside and whose name has the wanted words leaves the hand, moves to the middle in `PoseTime`, may turn with the box, and is held without weight. A function, sound and particles for in and out; `CanDetach`. The body that came out has to leave the box before it sticks again | All of it but the particles, which an event can start |
| The same, scripts `StartPlayerLookAt`, `FadePlayerFOVMulTo` | No area for zoom in Amnesia: a script turns the view and narrows it | The two in one, as an area |
| HPL3 and SOMA, [Zoom Area](https://wiki.frictionalgames.com/page/HPL3/Areas/Zoom_Area) | The player uses it and the view centres on it: `ZoomDistance`, `VerticalFOV`, a text, and a function that draws on it | Distance and width of the view. Ours is measured from side to side, as the player's own setting |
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

His body stays where it stood: a creature sees and finds him there.

## What a level without them pays

Nothing: no component, no hash and no save differs.

## Limits

- What sticks goes through walls on its way: keep the box free.
- A thing that hangs on a rope and is stuck was not tried.
- A stuck thing does not move with a lift, a door or a cart.
- Near a zoom area nothing else can be used: no keypad yet.
- He hears from where the view is.
- The whole room is drawn while the view is near, with no blur around the middle.

## The sample room

`socket_room` in the starter: a plate on the wall to look at, which shows a box on a block; a crate that goes into the socket on a block and opens the gate; a stone that does not fit. It is a blockout.

## Next step

Felipe's answers in `notes/overnight-decisions.md`, "The console, stick and zoom".
