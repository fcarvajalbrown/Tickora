# tickora-project

A Tickora project as data: the kinds of object a level can hold, the level itself, the file it lives in, and the list of changes with undo. It knows no window, graphics or tool server. The plan is in `docs/design/editor.md`.

## A level file

The same level always gives the same bytes. Objects are sorted by id, settings by name, and a value equal to its default is left out. Places are centimetres and turns are degrees, both kept as whole hundredths, so they reach the simulation without a float.

```rust
use tickora_core::rng::Rng;
use tickora_project::{Hundredths, Kinds, Level, Object, Value};

let kinds = Kinds::engine();
let mut level = Level::new("Cellar");
let id = level.fresh_id("point_light", &mut Rng::from_seed(7));
let mut lamp = Object::new(id, "point_light", [420, 150, 198].map(Hundredths::whole));
lamp.name = "Lamp by the stairs".to_string();
lamp.set(&kinds, "intensity", Value::Real(4.6)).unwrap();
level.insert(&kinds, lamp).unwrap();

let text = level.write();
assert_eq!(Level::read(&kinds, text.as_bytes()), Ok(level));
```

A file that cannot be read fails with the id of the object at fault. A setting or kind this version does not know is kept, listed by `Level::warnings` and written back as it was.

## Changes and undo

A `Project` holds the levels by file. It hands them out to read only, so every change is a command and lands in one list. A group of commands is one step: if one of them is refused, none happens.

```rust
use tickora_core::path::AssetPath;
use tickora_project::{Author, Command, Edit, Hundredths, Kinds, Level, Object, ObjectId, Project};

let file = AssetPath::new("levels/cellar.level.json").unwrap();
let mut project = Project::new(Kinds::engine(), [(file.clone(), Level::new("Cellar"))]).unwrap();
let before = project.level(&file).unwrap().write();

let id = ObjectId::new("start-k3f9").unwrap();
let start = Object::new(id.clone(), "start", [Hundredths::ZERO; 3]);
let place = Command::new(&file, Edit::Create(start));
project.run(Author::Agent, "Place the start", vec![place.clone()]).unwrap();
assert!(project.run(Author::Agent, "Place it again", vec![place]).is_err());

assert_eq!(project.undo().unwrap().name(), "Place the start");
assert_eq!(project.level(&file).unwrap().write(), before);
project.redo();
assert!(project.level(&file).unwrap().object(&id).is_some());
```

Each `Step` has its name, who made it, and for every change the command and the command that takes it back. A step that changes nothing is not kept. The newest 1,000 steps are kept; `Project::keep_steps` sets another number.

## A project folder

`ProjectFolder::open` reads `tickora.json`, every `levels/**/*.level.json` of a folder and its scripts, `levels/**/*.rhai` beside the level of the same name and `scripts/**/*.rhai` for all levels; `create` starts one where there is no `tickora.json` yet and writes nothing. `save` writes only the levels and scripts that differ from what was read, each through a second file that is then renamed, so a crash leaves the old one whole.

- It saves nothing when another program changed one of those files in the meantime.
- It deletes a file that was there when the project was opened only after `let_go` named it, which the editor does when the person agreed; any other that was deleted or moved makes it refuse. `was_undone` and `was_redone` take that leave back and give it again. A script that this project saved first, and that was undone since, is taken away again.
- `look_outside` finds what another program changed since, and `take_outside` makes it one step. Where the same setting has an unsaved change, `Outside::clashes` holds both and the caller says which one stays.
- `Backups` keeps dated copies of the files that changed in `work/editor/backups/`, and `bring_back` turns one into a step.
- `Conversion::look` lists what a project of an older engine needs and `convert` does it after a backup of the whole project, or leaves every file as it was. `convert_project` is the command for it.
- Links that leave the folder are not followed. `warnings` lists the ones it skipped.

## Kinds of a project

`kinds/<name>.kind.json` makes a new kind out of one of the engine: its own defaults, lines and settings. `ProjectFolder::open` reads them and a file with a mistake is a warning; a kind that no longer fits an object of a level is not used, also with a warning. A game that reads a level without a project calls `level_kinds`. `Kind::base` says what a kind is built on.

## Kinds

`Kinds::engine()` holds the kinds of `docs/design/objects.md`, such as `mesh`, `door`, `trigger` and `point_light`, and the settings of the world. A kind that does something also lists its events, actions and readings; those of the level itself are on `Kinds::world`. A game adds its own:

```rust
use tickora_project::{Kind, Kinds, Type, Unit, Value};

let mut kinds = Kinds::engine();
let bat = Kind::new("bat", "It hunts by sound")
    .has("hearing", Type::Real { min: 0.0, max: 10.0 }, Unit::None, Value::Real(1.0), "How well it hears")
    .unwrap();
kinds.add(bat).unwrap();
```

A kind of a game cannot have the name of one of the engine. A level that uses such a name for its own object, and does not fit the engine's kind, fails and says what to rename.
