# tickora-objects

What the placed objects of a level do while the game runs: their state, their events, and the functions that run on them. The plan is in `docs/design/objects.md`, "The order inside a tick" and "State that is hashed and saved". So far it plays triggers, exits, doors, keys, lights, sounds, notes, lamp oil, creatures, save places and checkpoints.

A game calls the stages in this order, once a tick:

| Call | Stage of the design |
| --- | --- |
| `Objects::begin_tick`, then `use_looked_at` when the player pressed Use | 1 |
| `Objects::run_functions` | 2 |
| `Objects::move_things`, with the physics of the game and who stands where | 3 |
| `Objects::move_creatures`, with a `Prey`: where the player stands, whether light falls on him (`lights_the_player` or his own lamp), and the noises he made | 6 |
| `Objects::look_around`, after everybody has moved, with the places from `creatures` | 8 |

`Objects::in_hand` gives the object that Use would reach now, with its prompt, for the screen. `use_object` uses an object by its id, wherever the player looks.

`Objects::open` takes a `Setup`: the level, the kinds, what the project says about `reading` and `saving`, and how many ticks each sound file lasts (`ticks_of_samples` works it out; `None` for a file that is missing or broken). It makes one entity for each working object, in the order of the ids, with `placed`, `switched` and the state of its kind as components of the `World`. The rest of the state, such as events, waiting calls and the table, is hashed by `Objects::hash_into` and saved by `Objects::save`. Call `Objects::place_solids` after opening or loading, so that the doors are solid before anybody moves; `move_things` does it by itself. `Objects::noises` holds what the creature may hear this tick, with 100 percent as 1. While a note stops the world it keeps what was heard before, for the creatures to hear when it is closed, so play sounds from `sounds` and not from here. To load, open the level, load the `World`, then call `Objects::load`; it refuses a save whose working objects are not those of the level and names the one that differs.

What the rest of the game asks after the stages:

| Call | What it tells |
| --- | --- |
| `stands_still` | A note is open and the project says `stops`. The game leaves out physics, player and creatures; the stages here leave themselves out |
| `hear_later` | While a note stops the world: keeps the noises the player made in the tick in which it opened, for the creatures to hear when it is closed |
| `is_reading`, `page` | A note is open, and what is on it. The player stands still. The next Use closes it |
| `lights_the_player` | Whether a lit lamp shines on the player, for the eyes of a creature |
| `light_at` | The light that the lit lamps throw on a place, as red, green and blue: each lamp gives its colour times its strength, less with distance and nothing at its reach, outside its cone or behind something solid. A lamp that fades counts by how far it has faded; the flicker is left out, so the answer may decide the game. `Shine::falls_on` is the same rule for a light the game carries itself, and `shine::add` sums them |
| `brightness` | How bright a lamp is drawn, with fade and flicker. Never hashed |
| `steady_brightness` | The same without the flicker, for a lamp the game lets waver in its own way |
| `sounds` | The files that begin to sound in this tick, each with its place |
| `drawn` | Every model to draw with its place and turn: the frame and leaves of a door, what still lies about, a lamp and, while it is lit, its glow with how bright it is |
| `playing` | The placed sounds that play, with place, volume and reach |
| `emitting` | Every emitter of particles with the clock of the air, when it was on, and its last bursts, in seconds. Only for drawing, never hashed; `Parts::emitters` of `tickora-level` turns it into what the renderer takes |
| `wanted_saves` | The saves to write once this tick is over: `ByHand` at a save place, `Checkpoint` by itself. The crate writes no file. Ask after `look_around`, also while `stands_still` |
| `used_places`, `give_back_a_use` | The save places used in this tick, by number. When the file cannot be written the game gives the use back, through a recorded input of its own, so that a replay never asks the disk |
| `filled` | Every `water` with how full it is, for drawing. One that is switched off is left out |
| `is_in_water` | Whether feet at a place stand in water, for the length of a stride |
| `wet_step` | The sound of a step there and how much louder it is, or nothing on dry ground |
| `puts_out_his_lamp` | Whether the lamp in his hand goes out now, where the level has `water_puts_out_lamp` |
| `ropes` | Every rope with its points, in two pieces once it is cut. One that is switched off is left out |
| `carts` | Every cart and trolley without a model of its own, with place and turn |
| `tracks`, `tracks_of` | The points of every track, for drawing |
| `oil_ticks` | Light poured into the player's lamp in this tick; the game fills its `Charge` with it right after Use, in stage 1, because a note that opens in the same tick would make it leave out its lamp |

## Creatures

`Objects::place_creatures` stands every creature on the floor, finds the points it may walk on and gives it random numbers from the seed of the game. Call it once after `open`, before the first tick and before loading a save; without it no creature moves. It takes `way::Solids`, the solid things that never move, and gives back what the maker should know, such as a creature that stands where it cannot walk. The points are never hashed or saved. `points` gives those of one creature, for muffling sounds round corners. `move_things` keeps doors from swinging into creatures by itself.

A player hides in a `hiding_spot` with the same Use as anything else, and `move_the_player` keeps him there. The game asks for three things more: `eye_of_the_player` turns the eye of the standing man into the one in the spot, `turn_to_where_he_looks_out` holds his view, called where `turn_to_what_he_climbs` is, and while `is_out_of_sight` only his own lamp counts for `Prey::is_lit`.

`creatures` lists those that are there, with place, yaw in hundredths of a degree, steps taken, and whether they are awake and hunting. Those that are switched off are left out.

`Scripts::read` takes the functions of a level from a project. Anything else that implements `Functions` can run in its place. `Objects::trace` keeps the last 256 things that happened, or why nothing did; an entry with `is_mistake` is one a test should fail on.

## Many levels

An `exit` with `leads_to` leaves a `Crossing` in the objects instead of an ending. The starter's `cellar.rs` shows the whole order; in short, in the tick after:

| Call | What it does |
| --- | --- |
| `run_functions`, then `begin_crossing` | The functions on `used` and `left` run while their level is still there. If one of them ends the game, there is no crossing |
| `Shelf::who_follows`, `Shelf::put_away` | Who comes along is worked out; the level becomes bytes with a print, and the player's components are handed over |
| `Shelf::take_out` | The other level, just built from its files, gets back what it kept, or the player comes in for the first time. A print that differs is an error |
| `Objects::arrive`, `Shelf::arrive` | `entered`, the sound of the arrival, a checkpoint once no creature hunts, and nobody within 4 metres of the door |
| `Shelf::tick`, once a tick after `run_functions` | The steps of a creature on its way, and its arrival |

Hash and save the `Shelf` with the rest. After loading, call `Shelf::tell_who_is_here`. `Shelf::crossed` lists the last 1,000 crossings with their prints, for people and agents. `Journal` holds the notes read, in every level, and `move_meters` moves the `MeterStates` of the player by their files.

`Away::put_away` lifts the player out and turns the rest of a level into bytes with a print, its hash. `Away::take_out` puts it back into a level just built from its files and refuses when the print differs; then `World::put_in` returns the player to his seat. Call `place_solids` after it. `Pack` is what the player carries, `MeterStates` his meters, both components of the player. `following::Beings` knows in which level each creature with a name is, and which are on their way through a door.
