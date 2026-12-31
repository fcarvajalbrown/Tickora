# What a creature senses and plans, while the game plays

Rows 12 and 13 of [what-1.0-still-needs.md](../research/what-1.0-still-needs.md). The view *Creature Senses* draws the settings of a creature where it starts. This page is about the playing creature.

## What exists elsewhere

| | HPL2, public source | Unreal | Tickora |
| --- | --- | --- | --- |
| Where it goes | Magenta balls and lines from the goal back to the creature (`cLuxEnemyPathfinder::OnRenderSolid`) | Not looked up | A magenta ball at the goal and a line along the way |
| Last known place of the player | A red ball of 30 cm (`iLuxEnemy::OnRenderSolid`) | A ball at the last known place, for sight | A red ball of 30 cm, for sight and hearing |
| How far it sees | A ball of the range that counts now, shorter in the dark | A line from its head | The slice it looks into, as far as the light he stands in lets it see |
| In words | Name, state, seen, detected, stuck at a door, distance (`iLuxEnemy::DrawDebug`) | Categories such as Behavior Tree and Perception, for one chosen creature | A panel for the chosen creature, and one line over each |
| Noises | A message "Sound Heard! Vol:" (`cLuxEnemy_Grunt`) and a list of all sounds that play | Hearing is one of the senses of Perception | A ring as wide as the noise is heard, for a second |
| Where it is switched | A debug menu of the game, for developers | A key in the game | Only in the editor, and by an agent |

Read in [LuxEnemy.cpp](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxEnemy.cpp) and [LuxEnemyPathfinder.cpp](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxEnemyPathfinder.cpp), and for Unreal in a summary of [AI debugging](https://dev.epicgames.com/documentation/unreal-engine/ai-debugging-in-unreal-engine). Colours and sizes are HPL2's where it has them.

## How it is built

- `tickora_play::minds` holds plain data: a `CreatureMind` (what it does, why, goal, way, sight), a `Glance` (who sees or hears what in this tick) and the `Watcher`, which remembers the last sight, the last sound and the noises of a second.
- `Objects::minds` and `Objects::glance` take `&self` and change no state. What only the view remembers is in the watcher, outside the game, so it is in no hash and no save.
- `Game::glance` and `Game::minds` are how a game takes part. Without them the panel says that the game does not tell. The starter has both. The mine has creatures of its own and does not tell yet.
- The editor owns the watcher and looks once a tick through `Running::frame_seen_by`. A finished game never calls any of it, and has no key, option or setting for it.
- `tickora_level::minds` makes the lines, for the editor and for `tickora_screenshot`.
- An agent's own server looks once in every tick it steps, so a first reading after a thousand ticks still knows where the player was last seen.
- `Inspector::lines` keeps what stands still apart from what moves. Before, one walking creature made it copy every triangle of the level again in each frame.

## What to know when reading it

- Sight is worked out again from where the creature stands after the tick. At the very edge of its reach it can differ from what the creature decided a step before. What it noticed and what it does are its own.
- The reason is told from what it does and from its senses. A creature with a tree of its own also names what that tree chose.
- The way goes from point to point. The creature cuts corners where it can walk straight.
- `Points::nodes_now` closes shut doors and what the creature gave up on. Whatever else keeps a creature out has to be added there, or the way is drawn through it.
