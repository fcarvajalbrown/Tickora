# tickora-assets

Reads a generated asset folder into meshes, textures, normal maps, gobos, material values, sounds and a layout. The same files can come from a folder during development, from one pack file, or from files a build embeds one by one with `include_bytes!` (`Embedded`). All give an equal `AssetSet`.

```rust
use tickora_assets::{AssetSet, Folder, pack};

let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/gen/lighting");
let from_folder = AssetSet::from_folder(folder)?;
let built = pack::build(&Folder::open(folder)?)?;
let from_pack = AssetSet::from_pack(built.bytes)?;
assert_eq!(from_folder, from_pack);
assert!(from_folder.mesh("room").is_ok());
# Ok::<(), tickora_assets::AssetError>(())
```

## What a folder holds

| File | Written by | Read as |
| --- | --- | --- |
| `meshes/*.glb`, `*.gltf` | you, or `tools/interior_kit` | `meshes`, by file name |
| `textures/*.png`, `*.jpg` | you, or `tools/cc0_textures/psx_bake.py` | `textures`, by file name |
| `audio/*.wav`, `*.ogg`, `*.mp3`, `*.flac` | you, or `tools/audio_bake` | `sounds`, by file name |
| `music/**/*.music.json` | you | `music`, by path: layers of sounds that follow the creatures ([echo-music.md](../../docs/design/echo-music.md)) |
| `manifest.json` | `tools/interior_kit` | `pieces` and `materials`, extra values for the meshes |
| `textures/materials.json` | `tools/cc0_textures/psx_bake.py` | extra values for the textures |
| `materials/**/*.material.json` | you, or `tools/surface_bake/material_file.py` | one material each, with its pictures; it counts before the two tables |
| `normals/*.png` | `tools/cc0_textures/psx_bake.py` | `normal_maps`, by file name |
| `gobos/*.png` | `tools/checker_maps` | `gobos`, by file name; `flicker_0.png`, `flicker_1.png` are the frames of `flicker` |
| `audio/manifest.json` | `tools/audio_bake` | extra values for the sounds |
| `layout.csv` | `tools/interior_kit` | `layout`: rows, with `anchor_` rows apart |

Everything may be absent, and files are found in subfolders without a list. `docs/design/own-files.md` says which formats are read and what is left out. A folder whose `manifest.json` is itself a sound table, such as `assets/gen/audio`, gives only sounds.

`recordings("hit")` returns the sound `hit`, or the numbered takes `hit_01`, `hit_02` in order.

`with_normal_maps()` gives every surface the normal map of the same name, unless its mesh already carries one. Ten meshes of the same stone then share one map instead of holding a copy each.

### Material values

A material file says everything about its material: metal, roughness, shine, glow, holes and pictures. `docs/design/surfaces.md`, "Material file", lists its members. Without one, the two tables described here count, and then what the model itself says.

`specular` is one number of at least 0 or three, `specular_power` is from 0 to 1. They come from the `materials` section of `manifest.json`, which `tools/interior_kit` copies from a `materials.json` beside the pieces when there is one. Without that section, they come from the entries of `textures/materials.json` that have them, as `tools/signs/paint.py` writes. `alpha` and `tile_m` in that table are optional:

```json
{ "materials": { "rock": { "specular": 0.035, "specular_power": 0.45 } } }
```

## Errors

`AssetSet::load_what_works` puts a placeholder where a file is broken and lists it in `faults`; parts of a file that are not supported are in `dropped`. The loaders above are strict instead: the first broken file is an error.

Nothing in a folder or pack makes the loader panic. An `AssetError` has the file, a `Problem` (`Missing`, `BadPath`, `Unreadable`, `Malformed`) and a reason. Paths are relative, use `/`, match the case on disk and cannot leave the folder, by `..` or by a link. The `sha256` values in the sound table are not checked.

## The pack

`tickora-pack <asset folder> <pack file>` loads the folder, writes the files it read, loads the result again and compares. It warns about assets no manifest names. `tickora-pack --check <pack file>` loads a pack and reports it. The same files always give the same bytes.

All numbers are little-endian.

| Bytes | Field |
| --- | --- |
| 8 | `TICKPACK` |
| 4 | version, 1 |
| 4 | number of files |
| 8 | length of the whole pack |
| 8 | FNV-1a 64 of every byte except these eight |
| per file | name length (2), name in UTF-8, content length (8), sorted by name |
| the rest | contents in the same order, with nothing between them |

The checksum finds damage, not tampering.
