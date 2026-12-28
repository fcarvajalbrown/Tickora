# The hunter for a placed creature, and its tree as text

Serves ADR 0012 and rows 63 and 64 of `docs/research/what-1.0-still-needs.md`. The settings are listed in `objects.md` under "Creature".

## Short answer

- A placed creature has a setting `mind`. `simple` is the mind it always had (`Stalker`). `hunter` is the mine's hunter (`Hunter`): it notices by degrees, runs to where it last sensed the player, combs places nearby, gives up, and in time moves on.
- `simple` is the default, so no level changes until its maker says so.
- The hunter's numbers and choices are settings of the creature, each with one line of help in Details.
- The tree is a text file. Empty `tree` means the ready-made one. `assets/trees/hunter.tree` in the starter is that tree, to copy and change.
- `model` gives the creature a model that moves, with an animation for standing, walking around, searching and hunting.

## What a maker does

1. Place a creature. In Details set `mind` to `hunter`.
2. Change what it should do differently: `notices_after`, `notices_at_once_within`, `hunts_noise_within`, `when_lost`, `combs_places`, `combs_within`, `listens_for`, `moves_on_after`, beside the senses and speeds it had already.
3. For another behaviour, copy `assets/trees/hunter.tree`, change it, and write its path in `tree`.
4. For a look, set `model` and the four animation names.

## The tree file

```
tickora-tree 0

first
  ask notices
    do chase
  ask has_lost_it
    do comb
  ask sent
    first
      ask lies_in_wait
        do lurk
      do sweep
  do prowl
```

- One line is one box: `first`, `ask` with a fact, or `do` with an act. What stands two spaces further in belongs to the line above.
- `first` takes the first of its branches that leads to a `do`. `ask` goes on to the one line below it when the fact holds. `do` ends a branch.
- The tree is asked again on every tick. It keeps nothing itself; what the creature remembers is in its state.
- The tree must always end in something to do: the outermost `first` needs a last branch that is a bare `do`.
- At most 16 steps inwards. No comments in the file.
- Facts: `notices`, `hears_it_near`, `on_its_trail`, `has_heard`, `stayed_too_long`, `called_off`, `has_lost_it`, `sent`, `lies_in_wait`.
- Acts: `prowl`, `sweep`, `lurk`, `withdraw`, `leave`, `answer`, `comb`, `track`, `chase`.
- Beside a graph: a graph file is boxes and wires in JSON, because its wires go anywhere. A tree has no wires, only what is inside what, so lines and indents hold all of it, and a changed line is one line in git. `ask` and `do` are the words of a graph's boxes. Drawn in the graph panel, each line becomes a box and each indent a wire.

### Mistakes

Each names its line. Examples, as the game prints them when it opens the level:

| Mistake | Message |
| --- | --- |
| Unknown act | its tree trees/mine.tree, line 17: no act is called "search"; the acts are prowl, sweep, lurk, withdraw, leave, answer, comb, track, chase; it uses the ready-made tree meanwhile |
| Unknown fact | line 4: no fact is called "tastes"; the facts are notices, ... |
| Tab | line 3: a tab stands here; indent with two spaces for each step inwards |
| Odd indent | line 3: is indented by 3 spaces; each step inwards is two spaces |
| Nothing under an ask | line 3: "ask notices" has nothing below it; a yes leads there |
| Two lines under an ask | line 5: an "ask" has one line below it; put several under a "first" |
| Can end with nothing | line 9: the tree can end with nothing to do; end it with a "do" of its own |
| File missing | its tree trees/mine.tree, is not there, or is not text; it uses the ready-made tree meanwhile |

A creature whose tree has a mistake still plays, with the ready-made tree, and the warning stands at the creature.

## How it is built

| Piece | Where |
| --- | --- |
| The tree as owned data, its reader and writer, mistakes by line | `tickora-play/src/tree.rs` (`Branch`, `Mistake`, `Words`) |
| The hunter stepping by any tree | `Hunter::step_as` with `Mind`; `Hunter::step` is the same with the ready-made tree, so the mine is untouched |
| The ready-made tree as text | `tickora-play/src/hunter.tree`, read by `read_tree`; a test holds it equal to `HUNTER_TREE` and to the starter's copy |
| The placed hunter | `tickora-objects/src/creature.rs`: `HunterPlan` from the settings, `HunterState` as a second component beside `CreatureState` |
| Reading a tree file | `Setup::tree_text`, given by the game; the starter reads from its assets folder |
| The model | `creature::drawn`, joined into `Objects::drawn`; `Creature::has_model` tells a game not to draw its own |

- `CreatureState` is unchanged, and `HunterState` is registered only in a level that has a hunter. So the hash and the saves of every level without one stay as they were.
- After each step the hunter's mode, target, facing, wait and stride are written into the creature's old `stalker` part. Doors, following through a level door, `is_hunting`, sleep and the editor read that part, and all of them work for a hunter unchanged. When one of them changes it (sleep, arrival in a new level, giving up at a blocked door), the hunter takes that over at its next step.
- The hunter walks on the same points as the simple mind, opens and breaks doors by the same rules, and leaves a blocked door alone in the same way.
- Distances in settings are centimetres. The hunter counts in points, so they are divided by the distance between points when it steps.

## What differs from the mine's hunter

Nothing in how it decides: the same `Hunter`, the same tree, the mine's numbers as defaults (0.5 s to notice, at once within 500 cm, 3 places within 1,800 cm, 1.5 s listening, moving on after 30 s). What a placed hunter lacks is what the mine gives its hunter from outside:

- No director. Nobody sends it to sweep an area, calls it off or lets it lie in wait, so `sent`, `called_off` and `lies_in_wait` never hold. Combing is not learned after being shaken off; `when_lost` says it from the start.
- It does not shun light and is not drawn by a hum.
- No roof falls on it.

## Tests

| What | Test |
| --- | --- |
| Reads, writes, mistakes by line | `tickora-play/src/tree.rs`, unit tests |
| The text tree hunts tick for tick as the one in Rust; a changed tree changes the hunt | `tickora-play/tests/hunter.rs` |
| Hunts through a door, loses the player, combs, gives up; `when_lost`; a tree from a file; a mistake as a warning; saved on every tick; one hash; the model and its animations | `tickora-objects/tests/creatures.rs` |
| In a starter level with the shipped tree it hunts | `templates/starter/tests/follower.rs` |
| The settings and their defaults are in `objects.md` | `tickora-project/tests/design.rs` |

## Choices taken, open for Felipe

Each was built as recommended. None is decided.

| # | Choice | Taken | Other options | What Amnesia and Unreal do | To undo |
| --- | --- | --- | --- | --- | --- |
| 1 | Form of the tree file | Indented lines, `first`, `ask`, `do` | JSON with boxes and wires as a graph file has (ADR 0009, 0020), lying beside the level; a Rhai script. The form taken is not near the graph's file: it was chosen so that a mistake has a line. This one is his to decide before anything is published | The Dark Descent has no tree: each enemy is a state machine in C++ (`LuxEnemy_Grunt.cpp`, see `docs/research/hunter-minds.md`). Unreal's trees are assets edited only as a graph | Replace `Branch::read` and `write` in `tree.rs`, and the two `hunter.tree` files |
| 2 | Words for `mind` | `simple` and `hunter` | `stalker` and `hunter`; a yes or no setting | Frictional names an enemy by its class, such as the grunt | Rename in `engine_kinds.rs`, `creature.rs`, `objects.md` |
| 3 | `when_lost` by default | `combs` | `looks_around`, as the mine's hunter does before it was shaken off once | The grunt searches for a set time around where the player really is; ours never knows that | Change the default in `engine_kinds.rs` and `objects.md` |
| 4 | Director for placed hunters | None | One director for each level, with its numbers as settings of the level | The Dark Descent has none. The Bunker's makers say they tie the stalker to what the player does, not to trigger points (`hunter-minds.md`) | Nothing to undo; it would be added |
| 5 | A tree with a mistake | The creature plays with the ready-made tree and a warning | Refuse to open the level; let the creature stand still | A script with a mistake in Tickora stays unused and the level opens | `HunterPlan::new` in `creature.rs` |
| 6 | Where tree files lie | In the assets folder, any path ending in `.tree`; `trees/` in the starter | Beside the level, as scripts and graphs do | Unreal keeps trees with other assets | `tree` setting and `assets::text_of_a_tree` in the starter |
| 7 | How the model moves | The animation of the state, without blending; a walk keeps time with its steps | Blending as `animated_mesh` does, which needs more saved state | The Bunker hides weak animation in darkness and flicker | `Look::poses` in `creature.rs` |
| 8 | Which numbers are settings | Those of the brief. Fixed: how fast a glimpse fades (2 a tick), staying within 900 cm, leaving to 2,400 cm away | Make them settings too | The grunt has numbers of this sort, such as its `HearVolume` (`hunter-minds.md`) | Add to `engine_kinds.rs` and `HunterPlan` |

## Limits and what is not tested

- Cost of a tick, eight creatures in the four test rooms, release build, one desktop computer: 162 µs with the simple mind, 230 µs with the hunter's (`what_eight_creatures_cost_in_a_tick`). Not measured in a large level. It floods the points from where it stands on every tick, as in the mine; the simple mind asks the stored zones. A large level may need the stored floods (`Nodes::steps_between`).
- A hunter that follows the player through a level door (`comes_along`) is not tested; the simple mind is.
- Not played by a person. Whether the placed hunter frightens is Felipe's to judge.
- The model is tested by name and time of its pose, not as a picture. Which way a model faces is as for any placed model with that turn.
- Changing `mind`, `tree` or a hunter's number while playing waits for the next start of the level.
- The editor's own view of a level reads no tree file; the warning about a tree comes when the game opens the level.
- With `combs_places` at 0 it still settles one step onto the point where it lost the player.
- Combing is tested in the four test rooms of `tickora-objects`, not in a starter level; there the test shows that it hunts.

## Next step

Felipe chooses the form and the place of the tree file (choice 1 and 6). If he takes the graph's form, `Branch::read` and `write` in `tree.rs` and the two `hunter.tree` files change, and mistakes name a box in place of a line. Then a test in a starter level in which the hunter loses the player and combs.
