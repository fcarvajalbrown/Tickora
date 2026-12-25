# tickora-objects

What the placed objects of a level do while the game runs: their state, their events, and the functions that run on them. The plan is in `docs/design/objects.md`, "The order inside a tick" and "State that is hashed and saved". So far it plays triggers, exits, doors, keys, and lamps that are lit or out; the other kinds are placed and can be switched on and off, and say in the trace that they cannot do more yet.

A game calls the stages in this order, once a tick:

| Call | Stage of the design |
| --- | --- |
| `Objects::begin_tick`, then `use_looked_at` when the player pressed Use | 1 |
| `Objects::run_functions` | 2 |
| `Objects::move_things`, with the physics of the game and who stands where | 3 |
| `Objects::look_around`, after everybody has moved | 8 |

`Objects::in_hand` gives the object that Use would reach now, with its prompt, for the screen. `use_object` uses an object by its id, wherever the player looks.

`Objects::open` makes one entity for each working object, in the order of the ids, with `placed`, `switched` and the state of its kind as components of the `World`. The rest of the state, such as events, waiting calls and the table, is hashed by `Objects::hash_into` and saved by `Objects::save`. Call `Objects::place_solids` after opening or loading, so that the doors are solid before anybody moves; `move_things` does it by itself. `Objects::noises` holds what the creature may hear this tick, with 100 percent as 1. To load, open the level, load the `World`, then call `Objects::load`; it refuses a save whose working objects are not those of the level and names the one that differs.

`Scripts::read` takes the functions of a level from a project. Anything else that implements `Functions` can run in its place. `Objects::trace` keeps the last 256 things that happened, or why nothing did; an entry with `is_mistake` is one a test should fail on.
