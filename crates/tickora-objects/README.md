# tickora-objects

What the placed objects of a level do while the game runs: their state, their events, and the functions that run on them. The plan is in `docs/design/objects.md`, "The order inside a tick" and "State that is hashed and saved". So far it plays triggers, exits, doors, keys, lights, sounds, notes and lamp oil; the other kinds are placed and can be switched on and off, and say in the trace that they cannot do more yet.

A game calls the stages in this order, once a tick:

| Call | Stage of the design |
| --- | --- |
| `Objects::begin_tick`, then `use_looked_at` when the player pressed Use | 1 |
| `Objects::run_functions` | 2 |
| `Objects::move_things`, with the physics of the game and who stands where | 3 |
| `Objects::look_around`, after everybody has moved | 8 |

`Objects::in_hand` gives the object that Use would reach now, with its prompt, for the screen. `use_object` uses an object by its id, wherever the player looks.

`Objects::open` takes a `Setup`: the level, the kinds, what the project says about `reading`, and how many ticks each sound file lasts (`ticks_of_samples` works it out; `None` for a file that is missing or broken). It makes one entity for each working object, in the order of the ids, with `placed`, `switched` and the state of its kind as components of the `World`. The rest of the state, such as events, waiting calls and the table, is hashed by `Objects::hash_into` and saved by `Objects::save`. Call `Objects::place_solids` after opening or loading, so that the doors are solid before anybody moves; `move_things` does it by itself. `Objects::noises` holds what the creature may hear this tick, with 100 percent as 1. While a note stops the world it keeps what was heard before, for the creatures to hear when it is closed, so play sounds from `sounds` and not from here. To load, open the level, load the `World`, then call `Objects::load`; it refuses a save whose working objects are not those of the level and names the one that differs.

What the rest of the game asks after the stages:

| Call | What it tells |
| --- | --- |
| `stands_still` | A note is open and the project says `stops`. The game leaves out physics, player and creatures; the stages here leave themselves out |
| `is_reading`, `page` | A note is open, and what is on it. The player stands still. The next Use closes it |
| `lights_the_player` | Whether a lit lamp shines on the player, for the eyes of a creature |
| `brightness` | How bright a lamp is drawn, with fade and flicker. Never hashed |
| `playing` | The placed sounds that play, with place, volume and reach |
| `oil_ticks` | Light poured into the player's lamp in this tick; the game fills its `Charge` with it right after Use, in stage 1, because a note that opens in the same tick would make it leave out its lamp |

`Scripts::read` takes the functions of a level from a project. Anything else that implements `Functions` can run in its place. `Objects::trace` keeps the last 256 things that happened, or why nothing did; an entry with `is_mistake` is one a test should fail on.
