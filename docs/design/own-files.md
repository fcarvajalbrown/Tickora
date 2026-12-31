# A person's own files

What the engine does with models, pictures and sounds that its own tools did not make.

## Models

- GLB and glTF, with every buffer and picture inside the file, beside it or written into the text. `crates/tickora-render/src/import.rs` reads them. PNG and JPEG pictures are read, up to 8192 pixels a side; anything over 2048 is halved until it fits.
- A picture belongs to its model: it is kept as `<file>/<material>`, so two models that both call a material "wood" do not mix. A material without a picture of its own takes the texture of that name in `assets/textures`.
- What the renderer cannot show is left out with a note that names the file and the thing: shape keys (morph targets), glass, the picture of the older specular and glossiness extension. Colours painted on corners are drawn; a second set of them is left out.
- Animations move bones, or whole parts without bones, with up to four bones for each corner. As an `animated_mesh` in a level the model plays them ([objects.md](objects.md#animated-mesh)); as a `mesh` it stands still in the pose it was saved in. Curves between keys are drawn as straight lines.
- Metal, roughness, shaded corners, glow and holes are read from the model, as numbers and pictures. A text file in `assets/materials` can say something else ([surfaces.md](surfaces.md), "Material file").
- Compressed models (Draco, meshopt) are refused, with the way to save them so that they load.

- OBJ, Blender files, a corrected unit and way up, and dropping files on the window: [more-files.md](more-files.md).

## Sounds

- WAV, OGG Vorbis, MP3 and FLAC, 8 to 32 bits, any usual rate, up to 30 minutes. `crates/tickora-audio/src/import.rs` turns each into 24-bit samples at 48 kHz when the game starts. The files on disk are not changed.
- Two channels stay two. A sound placed in the world is mixed to one channel, because its place decides the sides. With more than two channels, the front pair is kept.

## Finding files

- Everything under `assets/meshes`, `textures`, `materials`, `normals`, `gobos` and `audio` is found, subfolders too. The lists (`manifest.json`, `materials.json`) are only needed for extra values, such as shine.
- A file is called by its name without the ending. If two share a name, the second is called by its path.

## Bad files

- `AssetSet::load_what_works` never fails because of one file. `faults` lists what is broken and `dropped` lists what was left out. The editor, `tickora-mcp` and new games use it.
- In place of a broken model stands a one metre cube with magenta and dark squares, in place of a broken picture the same squares, and in place of a sound silence.
- `AssetSet::load`, `from_folder` and `from_pack` stay strict: the first bad file is an error. Packs and the coal mine use them, so a damaged download is not passed over.
- `doctor` fails on `faults`, names each file, and lists `dropped` as notes. It speaks of unpacking the archive again only in a packaged game.

## What was reused

| Need | Taken | Not taken, or why |
| --- | --- | --- |
| glTF | `gltf` | The engine's own reader covered only its own files. Its safety checks stay and run first, because `gltf` stops the program on some bad indices |
| JPEG | `zune-jpeg` | `image`, which brings many formats that are not needed |
| Sound files | `symphonia` | One library per format (`hound`, `lewton`, `minimp3`, `claxon`) |
| Changing the rate | Own code, `resample.rs` | `rubato` picks its instructions by processor, so its samples can differ between machines, and the audio hashes would too |

Nothing here was ported from HPL2. MP3 and OGG are decoded with floating point, so their samples have not been shown to be equal on Windows and Linux. WAV and FLAC use whole numbers. No sound enters the hashed state of the simulation.

## Tried with

CC0 files from their creators, in a new game made with `tickora-new`: Fox (a skeleton and three animations), Avocado and BoomBox from the Khronos samples; a lantern, a stove and a chair from Poly Haven (`.gltf` with separate files); an OGG and an MP3 in stereo at 44.1 kHz from OpenGameArt, and a FLAC converted here from the WAV of the same MP3; a 24-bit WAV from BigSoundBank. Beside them, a model cut in half, a text file called `lamp.wav` and an `.fbx`.
