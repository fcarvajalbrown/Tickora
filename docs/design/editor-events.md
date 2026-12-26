# What happens, in the editor

Steps 20 to 22 of [objects.md](objects.md) and a part of 23, as built. The code: `rows.rs` and `wiring.rs` in `tickora-script` read, write and check the steps and know no window; `when.rs`, `links.rs` and `models.rs` in `tickora-editor` show them; `scripts.rs` in `tickora-mcp` gives them to agents.

## How it works

- An event is a line under `on` of the object, and its steps are a function in the script beside the level. Nothing new is stored: the text is what the game plays.
- A function is shown as steps only when it holds nothing but actions, `say` and `after`, each written out. One comment, `if` or variable, and it is only named, with its file and line. The editor never rewrites it.
- *Wait* ends a function and begins a second one, `trap_entered_2`. The two show as one list as long as nothing else runs the second.
- Each change is one step of undo over level and script together.

## Choices left open for Felipe

Each was built the way that comes first.

| # | Question | Built | Other way | To undo it |
| --- | --- | --- | --- | --- |
| 1 | Who names a function? | **The editor, after the object and the event.** A person who never saw code meets no function names. Amnesia's level editor has a field where the maker types the name of a function that he then writes himself | A field for the name, as the design has it | Put a text field in the row of the event; `Change::Run` and the name are there |
| 2 | An object gets a name that another has. What do the steps that meant it do? | **They keep to it, by its id.** Copying a lamp breaks nothing | A mistake asks the maker to rename one | Take `keeping_names` out of `OpenProject::run` |
| 3 | An event is removed. What of its function? | **It goes too, when only that event ran it and it is a list of steps.** Text written by hand stays | It always stays in the script | `Change::Remove` in `wiring.rs` |
| 4 | A trigger is copied. Do both share their steps? | **Yes, as in the design, and Details says so with a button that gives this one its own** | A copy always gets its own steps | Run `Change::Separate` in the same step as the copy |
| 5 | Where is the section in Details? | **Above the settings of the kind**, because a door has more than twenty of them. In Unreal the events are at the end | Last | One line in `Details::show` |
| 6 | Lamps are drawn in the editor as they are at the start of the game: one that is not *Lit* gives no light | **Yes, as in the design** | Always lit while editing | `is_lit` in `LevelView::new` |

## Not built

- The functions of the folder `scripts/`, which every level shares, are named and chosen but not changed as steps.
- Conditions. A step that depends on something, such as *only if the lamp is lit*, is text.
- Choosing an object for a step with a click in the 3D view. It is chosen by name; past 12 objects the list has a search field.
- The glow of a lamp's model, the arc of a door and script files in the content browser.
- A change to steps shows at the next Play, not in the running game (step 19).

## Next step

Step 19: a change to steps acts in the running game (`crates/tickora-app/src/session.rs`, `play.rs` of the editor). After it, a list of files for the settings that take a sound or a model: their paths are still typed in Details, though *Add* lists them. Step 24, the limits measured, and step 25, models of a key and a note, are untouched.
