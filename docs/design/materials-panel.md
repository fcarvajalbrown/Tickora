# A panel for materials

How a maker changes what a surface looks like, in the editor and with clicks. The file itself is in [surfaces.md](surfaces.md#material-file), decided in [ADR 0016](../adr/0016-one-text-file-per-material.md).

## What it does

- **Open.** Click a material in the Content Browser, or click the surface of an object that is already chosen. A surface whose material has no file yet offers *Make Its Material*, which writes one that begins with the look it has now. The older highlight of a table such as `materials.json` becomes roughness and shine, which is close and not exact.
- **Look.** A ball or a wall in a small lit view. The level is drawn with the same values while a number is dragged.
- **Change.** Numbers are sliders with their number; a click types it. Colours have a picker. Pictures are chosen from the project, each with a small view.
- **New, Copy, Put on, Take Off.** *Put on* sets `material` on every chosen mesh.
- **One history.** Every change is a step beside those of the level, so Ctrl+Z takes it back. Ctrl+S writes the file.
- **The file stays yours.** Only the changed value is rewritten. Order, spaces and lines the engine does not know stay as they were.
- **Mistakes** stand at the top with their line and the lines around it.
- **Agents** use `tickora_read_material` and `tickora_set_material`, in the same history.

## What Amnesia does

Read in [HPL2's material editor](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/editors/common/EditorWindowMaterialEditor.cpp), a program of its own:

| HPL2 | Tickora |
| --- | --- |
| New, Open, Save, Save As | New, Copy; Ctrl+S saves with the level |
| Preview on a box, cylinder, sphere or plane that can turn, two lights with a colour each, a flat or cube map background | A ball or a wall, two fixed lights |
| A form: type, physics material, blend mode, texture units with a small picture each, UV animations, values of the type | The values of our file. Physics is a setting of the object |
| A type has its own list of values, and the form is made from it | The same: `MEMBERS` in `crates/tickora-render/src/material_members.rs` |
| A `Material` setting on primitives, such as planes; models keep their own | A `material` setting on every mesh |

Unreal's material instance adds what is used here beyond that: the level changes with the slider, and one undo.

## How it is built

| Part | Where |
| --- | --- |
| The list of values: name, limits, usual value, group, help | `tickora-render`, `material_members.rs` |
| Change one value of a JSON text and leave the rest | `tickora-project`, `member_text.rs` |
| Text files as steps, saved, read again from outside | `tickora-project`, `text_file.rs`, `Edit::Text` |
| Reading a file as values and mistakes, writing a value | `tickora-level`, `materials.rs` |
| New numbers without reading pictures again | `tickora-assets`, `wear.rs` |
| The panel | `tickora-editor`, `material.rs`, `samples.rs`; its fields are those of Details |

- **A new value needs no code in the editor.** It needs one line in `MEMBERS`; a test fails until it has one. The lines of `pools` and `mirror` are there already and show as soon as the reader of the file knows them.
- **Only numbers changed:** they are swapped in the loaded set, and the renderer sends no picture. A test counts them. A picture, a type or a new file reads the set again, with the pictures, models and sounds that were read before.
- **The panels of particles, glass and sounds can share** `Edit::Text` with one line in `TEXT_FILES`, `member_text.rs`, and `Details::form`, which draws any list of fields.
- **The renderer is not changed.** Two small functions in `surface.rs` tell which values the reader knows.

## Choices, all open for Felipe

| # | Question | Built, and why | Other | Undo it |
| --- | --- | --- | --- | --- |
| 1 | What does *Put on* cover in a model with several materials? | **The whole object.** One setting, easy to see and take off. Amnesia does so on its primitives | One slot for each material of the model, as Unreal | `dressed` in `tickora-level/src/view.rs` |
| 2 | Where does the panel open? | **As a tab beside Details**, because that column is made for forms | A window of its own, as in Amnesia | `Panel::neighbour` |
| 3 | Does a second click on a chosen object open its material? | **Yes, it was asked for.** It covers Details until its tab is clicked | Only from the right click menu | The block with `surface_of` in `view.rs` |
| 4 | What is saved with Ctrl+S? | **Levels, scripts and materials together** | A Save of its own in the panel, as in Amnesia | `ProjectFolder::save` |
| 5 | Which shapes has the small view? | **Ball and wall**, as asked | Amnesia's box, cylinder, sphere and plane, turning | `Sample` in `samples.rs` |
| 6 | A value set back to the usual one | **Its line leaves the file** | The line stays with the usual number | `with_value` in `materials.rs` |
| 7 | What does a new material begin with? | **White, roughness 0.8**, so its first slider does something | Empty | `new_material` |

## Not built

- *Play in Window* keeps the materials it began with, and shows none that is not saved. Play in the 3D view follows both ([editor-events.md](editor-events.md#files-of-assets-while-it-plays)).
- Pictures cannot be dragged onto a field, nor a material onto an object.
- Deleting or renaming a material in the editor.
- Glass, and the values that are only kept: `two_sided`, `clear`, `bend`, `reflection`.
- A click on a stain does not open its material; the Content Browser does.
