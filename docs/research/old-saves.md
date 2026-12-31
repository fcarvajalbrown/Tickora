# Old saves after an update

Way B was chosen: [0029](../adr/0029-a-save-lives-through-an-update.md).

## What happens today

Run 52889633127, Windows and Linux, `crates/tickora-core/tests/old_saves.rs`:

- A component with one field more refuses the save: "component miner in the save does not fit this game: missing field `armour`".
- A part written as a plain row refuses it too: "invalid length 1, expected struct OneMore with 2 elements". Two parts are written so: physics (`physics/saving.rs`) and the levels put away (`objects/shelf.rs`). The rest keep field names.
- With `#[serde(default)]` a new field is read from an old named part, or at the end of a plain row. Not in the middle of a row.
- A field taken away is ignored without a word: the save loads with another state hash. The game window never compares (`app/stage.rs`, `core/sim.rs`). `tickora_load_game` does and says `matches_saved: false`.

The starter's player sees: "This save is from before the level or the game was changed, so it cannot be loaded." The reason goes to the log.

## What refuses a save made before a level changed

| Check | Refuses when |
| --- | --- |
| `physics/saving.rs:58` | anything in the level's built collision differs: walls, solid shapes, placed models, physical materials |
| `physics` solver load | a mesh of the level is not found by its hash |
| `objects/plan.rs:514` | an object is gone, new, of another kind, or the objects come in another order |
| `objects/away.rs:84` | a level put away comes back with another print |
| `starter/cellar.rs:740`, `:847` | a saved level can no longer be reached |
| `objects/stages.rs` load | a dropped item or open note no longer exists |
| `core/ecs/world.rs`, `save/mod.rs` | a part is missing, extra or unreadable |
| `core/sim.rs` | a recorded input cannot be decoded |

## The Dark Descent

Public source, read and not tried. The save carries no version of game or map. It names the map, the current `.map` file is loaded, and the saved data is laid over it, matching entities by number (`LuxSavedGame.cpp`, `LuxSaveHandler.cpp`). A saved entity that is gone is logged and skipped. A saved member the class no longer has gives a warning; a new one keeps its usual value (`SerializeClass.cpp`).

It is not flawless. Dynamic entities are not taken from the new map but recreated from the save (`abLoadEntities` false), so a patch cannot add one to a visited map; an item the save does not list as active is removed. A door the patch locks is unlocked again.

The Bunker and SOMA: four searches found nothing.

## Unreal

Epic's page on versioning: a removed field is ignored, a new one holds its default, and custom versions let code convert old data. A SaveGame holds only what the game copies into it, so the game decides how a changed level takes it.

## Three ways

Days are agent days, estimated.

### A. Guard the engine side only

Every new field gets a usual value, the two plain rows get field names or their own number, and an old save kept in the repository is loaded in CI.

- Player: keeps saves through engine updates, not level updates.
- Cost: 2 to 3 days.
- Files: `core/save`, `physics/saving.rs`, `objects/shelf.rs`, saved types, one test and file.
- Risks: names make the physics part bigger and slower (not measured). The solver's inner types each need care.

### B. Exact save, with a carried record as fallback

The save stays as it is and also holds a small record by level id: level, last checkpoint or place, pack, meters, pages, objects used, opened or taken, levels put away. If the exact load works, nothing changes. If not, the level is built from the new files and the record is laid over it, as Amnesia does. The player is told.

- Player: keeps progress; loses where loose things and creatures were and running timers.
- Cost: 5 to 7 days, with A's stored old save.
- Files: a new `objects/carried.rs`; `core/sim.rs` (load without the old replay); `objects/plan.rs`, `shelf.rs`, `away.rs`; starter `cellar.rs`, `game.rs`, `screens.rs`; `mcp/saved.rs`; `saving.md`, `compatibility.md`, an ADR.
- Risks: a moved key or one-time trigger can leave a player stuck; scripts must allow for it. The second load needs tests; the record may only grow. Earlier saves stay lost, so build it before the first release.

### C. No snapshot: save by id only

As Amnesia: state by id over the current level, physics rebuilt.

- Player: any update keeps the save, but no load is exact: piles settle anew.
- Cost: 10 to 15 days.
- Files: nearly all of the saving code.
- Risks: breaks the promise that a loaded game goes on exactly, which tests and agents rely on; objects inside new walls.

## Recommendation

B. It gives what Amnesia gives when an update changed something, and keeps the exact load, which Tickora's proofs rest on, when nothing did. A leaves the worst fault, a level patch.

A differing state hash (bug 9) should not alone refuse a save, or a harmless removed field would. Under B it can start the fallback.

Recordings (`.tkil`) stay tied to their build under all three.

## Not checked

Named physics' size and speed; whether our scripts would break under B; Amnesia or Unreal in play after a patch.
