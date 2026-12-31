# More kinds of files, and dropping them in

OBJ models, Blender's own files, SketchUp, CSV tables, and files dropped on the editor's window. [own-files.md](own-files.md) has the kinds that came before.

## How others do it

| Who | Models | Units and way up | Tables |
| --- | --- | --- | --- |
| HPL3 | DAE, and FBX, which its wiki calls [more likely to crash](https://wiki.frictionalgames.com/page/Blender) | The wiki says to [change the `up_axis` tag in the DAE by hand](https://wiki.frictionalgames.com/page/Blender). Its page for HPL1 wants metres; nothing was found for HPL3 | None found in one search and in our notes on The Bunker. This is not the full search the project asks for |
| Unreal | Copies the file into the project and asks a few questions | Part of those questions, kept with the asset | [Data tables](https://docs.unrealengine.com/4.26/InteractiveExperiences/DataDriven): the first column names the row, and a struct made first gives each column its type |

Taken: Unreal's copy into the project and its rows by name. Not taken: the questions at each import, since a usual reading fits most files and can be corrected after; and the struct, because a cell shows by itself whether it is a number.

## Dropping

`dropping.rs` and `arriving.rs` in `tickora-editor`.

- A file goes into the folder shown in the Content Browser when its kind belongs there, or else into the usual folder of its kind. A model brings the materials and pictures it names, if they lie beside it or below.
- Dropped on the 3D view, models are placed too. Each placing is one step that Undo takes away.
- A name that is there asks: *Replace*, *Keep Both* or *Cancel*. A model with other files goes into a folder of its own when both are kept, so its links still fit. The same file again is not copied.
- *File > Take Back Dropped Files* removes the last drop and puts back what it replaced, from `work/editor/replaced`. A file that changed since is left.
- Copying runs beside the editor. A file is written under another name first, so a stop in the middle leaves nothing half done. The limit is 1 GB a file.
- `winit` tells no mouse position while files are dragged on Windows. The editor waits 0.4 s for the mouse to move after the drop; without that, the files only go into the folder.

## OBJ

`crates/tickora-render/src/import/obj.rs`, our own. `tobj` and `obj-rs` were known by name and not compared, because a new crate needs Felipe's answer.

- Read: groups, MTL materials, painted corners, negative numbers, polygons with inner corners (cut by ears, with a limit on the work), smoothing groups, all line ends, a comma as decimal point.
- `UBX_`, `UCX_` and the other names for collision work as in glTF.
- The usual reading is one metre a step with Y up, as Blender writes it. A comment such as `# File units = inches` is followed. A model over 100 m or under 1 cm is told in the warnings.
- Not drawn, and told: glass, pictures of roughness and metal, curves, lines.
- Limits: 256 MB, 6 million corners, 4,096 materials.

## Way up and unit

Choose a model in the Content Browser and set *Way up* and *One step is*. It works for every kind of model and is kept in `assets/meshes/readings.json`:

```json
{ "meshes/chair.obj": { "up": "z", "unit_cm": 2.54 } }
```

The table exists only when something was corrected. Collision is built again when it changes.

## Blender files

`blender.rs` in `tickora-editor`.

- `barrel.blend` in `assets/meshes` becomes `barrel.blend.glb` beside it, and again when the file changes. Levels name the GLB, so a finished game and other makers need no Blender.
- Blender is looked for in `TICKORA_BLENDER`, the `PATH` and the usual folders. When it is missing, the editor says where to get it.
- It runs unseen, at low priority, with `--factory-startup --disable-autoexec`, so scripts stored in the file do not run.
- It is stopped after 5 minutes and when the editor or project closes. If the editor itself dies, Windows ends it through a job; on Linux our export script watches for that.
- What comes out is read once before it takes its place.

## Tables

`tables/prices.csv` in the project. `table_file.rs` in `tickora-project`.

```rust
let cost = cell("prices", "lamp", "cost");
```

| Word | Answers |
| --- | --- |
| `cell(table, row, column)` | A whole number, a number with up to 2 digits, yes or no, or a text |
| `has_row(table, row)` | Whether the row is there |
| `count_rows(table)`, `row_at(table, 1)` | How many, and the name of the first |

- Commas, semicolons and tabs part the cells. With semicolons, `12,5` is a number.
- No floats: numbers are hundredths, as everywhere in the simulation. `007` stays text.
- A mistake is told with its line and only that row is left out. A table that cannot be read at all leaves a running game as it was.
- A change is read while the game plays in the editor.
- Double-click a table to see it. An agent has `tickora_read_table` and `tickora_write_table`.
- Tables are not in the hash of the state, but belong to what a recording was made with, only in projects that have some.
- Limits: 4,096 rows, 64 columns, 256 tables.

A graph has no box for a cell yet: it runs a script function that reads it. A wrong table name in a script is told when it runs, not before.

## Not measured

The time to read a large OBJ, and a real Blender: the tests use a small program in its place.
