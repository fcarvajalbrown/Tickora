# What happens, in the editor

Steps 20 to 22 of [objects.md](objects.md) and a part of 23, as built. The code: `rows.rs` and `wiring.rs` in `tickora-script` read, write and check the steps and know no window; `when.rs`, `links.rs` and `models.rs` in `tickora-editor` show them; `scripts.rs` in `tickora-mcp` gives them to agents.

## How it works

- An event is a line under `on` of the object, and its steps are a function in the script beside the level. Nothing new is stored: the text is what the game plays.
- A function is shown as steps only when it holds nothing but actions, `say`, `after`, and the two forms below. One comment, variable or other `if`, and it is only named, with its file and line and a button that opens it. The editor never rewrites it.
- *Wait* ends a function and begins a second one, `trap_entered_2`. The two show as one list as long as nothing else runs the second.
- Each change is one step of undo over level and script together.

## Conditions

*Only if* is a step. What stands below it is done only when it is so. *If not, do* adds what is done instead, and then the steps end:

```rust
fn trap_entered(me, who) {
    if !object("Lamp").is_lit {
        say("It is too dark.");
        return;
    }
    object("Door").open();
}
```

![The trigger Trap asks for the key and for having been entered before; the same steps as text beside it](editor-only-if.png)

- **The lists offer what the objects have:** the yes or no readings of each kind, both ways round: *is lit*, *is not lit*. Of a key it says *the player has it*.
- **Something happened before** lists the events of the level. Choosing one puts *Remember* at the head of the steps of that event, `set("Bang: finished", true)`, and asks for it here, `get("Bang: finished", false)`, in one step of undo. *This itself, so not the first time* remembers itself after asking.
- **The player carries** lists the items of the project by the words the player reads: *the player has it*, *has 3 or more*, *has fewer than 2*, and each the other way round. It is written `has("fuse")` and `count_of("fuse") < 3`. *Give* and *Take Away* are steps of a placed item.
- Several *Only if* one below the other must all be so. *Or*, any other comparison of numbers, and a condition inside *If not* are text. So is *Wait* inside *If not*.
- Amnesia has no such lists: its level scripts ask with `GetLocalVarInt` and `HasItem` in an `if`, and remember with `SetLocalVarInt`. The text written here has the same form. Unreal draws a *Branch* with two ways out, which a list cannot show.

## While the game plays

A change goes to the game in the 3D view as soon as it is made. `taken_while_playing` in `tickora-objects` says what the running game can take, and the game keeps its state: where the player is, what was used once, what waits.

| At once | From the next Play |
| --- | --- |
| Steps, events, names, scripts | New objects, and objects of another kind |
| Prompts, messages, what a note says, the key of a door | How a thing starts: lit, locked, open, asleep, switched on |
| Speed of a door, colour and strength of a lamp, loudness, reach, the senses and speeds of a creature | Another model or sound chosen for a thing, sizes of solid things |
| Whether a loose thing can be held: the player lets go of it at once when it no longer can | Shape, size, weight and material of a loose thing; weight and travel of a drawer or a lid; whether a door is dragged |
| Place and size of what has no body: triggers, ways out, checkpoints, sounds | Place of everything else; the settings of the world |

Details names what waits for the selected object. A script that cannot be read changes nothing: the game goes on with the last good one, and Details says so with the line. The recording of such a session is marked with the tick of the first change, and `--replay` says that only what came before gives the same. A game takes part by writing `Game::change`; the starter does. One that does not is told to start again. *Play in Window* takes changes at its next start. In a game of several levels the running game takes the changes of the level it was started in; when the player is in another one, they are there when he comes back.

## Files of assets while it plays

A material, a picture, a model or a sound that any program or an agent saves is seen or heard within about a second, in Play in the 3D view and in the 3D view without a game. The game does not stop and keeps its moment.

| File | In the running game | From the next Play |
| --- | --- | --- |
| Material (`.material.json`), also one not saved yet in the panel or changed by an agent's tool | All of it | Nothing |
| Picture | All of it | Nothing |
| Model (`.glb`, `.gltf`) | What is seen, animations too | What is solid, the ways of the creatures, how long an animation lasts for the rules |
| Sound, music | What is heard, also one that is playing now | How long it lasts for the rules (*finished* comes when the old one would end), how many takes it has, a sound under a new name |

The status bar says which file was read and what waits; Details says it for the selected object. Loading a saved game or a checkpoint opens the level again, so the solid shape is new from there on too.

- **Broken or half-written:** a file counts once it stood still between two looks, or after four looks. One that cannot be read keeps the last good one, and the status bar says so once. The warning stays in the list until it is mended. A broken material file is looked at twice before it becomes a step.
- **Deleted:** while the game plays, the last good one stays and the status bar says that the file was deleted. When the game ends it is as when a file is missing at the start: the placeholder for a model, silence for a sound. A deleted material file becomes a step only then, which Undo takes back. Without a game a deleted file is missing at once.
- **What wants to stay repeatable:** nothing of a file reaches the state of the running game. Its lengths and shapes are those it began with (`Rules` in `level.rs` of the starter). The recording is still marked with the tick of the first change, as after a changed step, because a later replay reads the new files.
- **Levels, scripts, items, meters and the other text files that another program changes** still wait until the game ends or until the person saves, because they can need a question. A save during Play reads them all first. Material files do not wait, unless the same one has an unsaved change.
- **An item that gets another name or is deleted while the game plays.** The running game still knows the old name. When a script changed with it, no change of the level reaches the game until the next Play or until Undo; the status bar and Details name the item.

How it works: one thread looks at the times of the files, twice a second and four times while something changes, reads only what changed, and makes it ready for the graphics card in pieces of 256 KB. Then it wakes the window, whose own thread exchanges the finished set. While nothing changes, a resting editor draws nothing. The parts: `Kept` and `again.rs` in `tickora-assets`, `ProjectAssets::look` in `tickora-level`, `ready.rs` in `tickora-render`, `watch_assets` in `tickora-editor`. No library was added: the look at changed times was there.

How others do it: HPL2 reloads when told to. Unreal's editor watches the content folder and imports again. Bevy's asset server watches files. Taken: watching, because a person who works in a paint program should not have to come back and press a key.

A game takes part by writing `Game::wear`; the starter does. The mine and `crates/rooms` do not, so they show new files when their program is started again, and the status bar says so. The 3D view without a game shows them for every project.

Measured four times, release build, 960 by 540 on the PC with the RTX 3060, three times with nothing else running: a frame usually took 1.4 to 1.9 ms. The longest in the three seconds after a save:

| Saved | Longest frame, quiet computer | Read after |
| --- | --- | --- |
| Nothing | 4.2 to 6.9 ms | |
| Picture of 1,024 by 1,024 | 4.6 to 6.2 ms | 0.3 to 0.6 s |
| Material | 5.4 to 10.2 ms | 0.2 to 0.5 s |
| Model (the creature's body) | 5.5 to 6.0 ms | 0.2 to 0.4 s |
| Sound of 2 seconds | 4.6 to 6.8 ms | 0.3 to 0.6 s |

Since then a file has to stand still for a quarter of a second instead of a tenth, so add about 0.15 s to the last column for pictures, models and sounds.

In the fourth run, just after builds and tests, one frame after the sound took 164 ms. It did not come back in the three quiet runs, and its cause was not found. Read in the code afterwards: that run had no backups and the sound no picture for the card, so neither explains it. What can hold a frame of the window after a change:

- **A material file changed by another program, in the real editor.** Its backup is written through to the disk on the thread of the window, then all backups are counted (`take_outside` in `open.rs`, `thin` in `backup.rs`). Not measured; the measurement above ran without backups.
- **Any changed file of assets.** The starter makes its list of sounds and the parts of the level anew on the same thread (`bank` in `sounds.rs`, `parts` in `level.rs`), more in a larger level.
- **The watching thread** reads every file again, and for a changed picture makes its smaller levels on all cores, so the window can wait for its turn. It holds the lock of the graphics card for 256 KB at a time.

None is shown to be the cause, so nothing was changed.

Not measured: a GTX 1080, a picture above 1,024, many files at once, a project as large as the mine.

### The game in its own window

*Play in Window* is another program, and nobody tells it about files. It has the new ones at its next start. It would need: a word on its command line that the editor gives and a finished game never has; the same `ProjectAssets::look` in the loop of `window.rs`, for which `tickora-app` has to depend on `tickora-level`; `make_ready` on the window's own graphics device; and the call of `Running::wear`. Unsaved materials and changed steps would still need the link. That is more than a few lines, so it is not built.

## The script in a panel

*Open the Script* in Details, or *Window > Script*. Words of the language, words of the engine, texts, numbers and comments have their colours. A mistake is named above the text with a button that goes to its line, and the line is marked. What is typed becomes one step of undo after a second of rest or when something else is clicked, and Ctrl+Z there takes back the last step of the whole project, not a letter. A text with a mistake is kept too, so nothing typed is lost.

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
| 7 | What does a condition look like? | **A step that lets the rest pass or ends it, as a list reads.** It joins with *Wait* and needs no boxes inside boxes | Two lists side by side, *then* and *otherwise*, as Unreal's Branch | `Row::OnlyIf` in `rows.rs` and its line in `when.rs` |
| 8 | Who remembers that something happened? | **The editor writes it where it happens, when somebody asks for it.** The table then holds only what is asked for | The engine remembers every event of every object. No line in the script, more to save | `Change::OnlyAfter` in `wiring.rs` |
| 9 | Many objects of one name, such as eleven walls | **One row, *Wall (11)*, that a click opens**, from five on. A click on a wall in the 3D view opens it too | A row for each, as in Unreal | `MANY_ALIKE` in `outliner.rs` |
| 10 | What is a copy called? | **The next number: *Lamp 2*.** Two of one name cannot be told apart in a list | The same name, as before | `next_name` in `deeds.rs` |
| 11 | Does a change reach the running game without asking? | **Yes, as HPL3 reloads its scripts while the game runs** | A button *Send to the game* | The call of `follow` in `app.rs` |
| 12 | Ctrl+Z in the script panel | **Takes back a step of the project**, so script and level never part | Takes back letters until the panel is left, then steps | `is_of_history` in `EditorApp::typed` |
| 13 | How many of an item can a condition ask for? | **Up to 5 from the list**; a greater number written as text is read, shown and kept | A field for any number | `MOST_TO_CHOOSE` in `when.rs` |

## Not built

- The functions of the folder `scripts/`, which every level shares, are named and chosen but not changed as steps.
- *Or* between conditions, numbers such as how often a save place was used, and who came in.
- A new name for something remembered is not followed by the steps that ask for it; they turn yellow and say so.
- The key of a door is chosen by name and not yet by a click in the view. The item under *Opens With* is typed, not chosen.
- Changes to a level the running game was not started in wait for the next Play. Details says so.
- *Give* and *Take Away* need an item of that sort placed in the level, because a step tells an object. As text, `give("fuse", 1)` needs none.
- An arrival is in no list of events: its kind has nothing that happens and nothing to do.
- Changed files of assets in a game in its own window, see above.
- The glow of a lamp's model, the arc of a door and script files in the content browser.

## Next step

The small room of `docs/making-a-game.md` built with clicks alone by somebody who did not build the editor, and what stopped them. After it, `Game::change` in the mine, step 24, the limits measured, and step 25, models of a key and a note.

For the files of assets, on a quiet computer:

```bash
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=C:/Projects/Tickora/target/live
bash tools/build/gnu-env.sh cargo test --release -p starter-game --features editor --test live_files
bash tools/build/gnu-env.sh cargo test --release -p starter-game --features editor --test live_files -- --ignored --nocapture
```

The second one prints the table of longest frames; it ran on the RTX 3060 and has still to run on a GTX 1080. Then somebody saves a picture from paint.net and a sound from an audio program while the game plays in a real window, and listens for a click where a playing loop changes.
