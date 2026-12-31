# Making assets

Every mesh, texture and sound in Tickora is built by a script from a JSON spec. An agent edits the spec, runs the script and checks the result without opening an editor. Specs live in `specs/`, baked files in `assets/gen/`, and raw downloads in the git-ignored `work/`.

The commands below run from the repository root, and the output under each one is what it printed. The examples write to `work/`, so they leave the committed assets alone; the texture bakes are the exception and say so. The paths are as Windows prints them.

## Setup

```
python -m venv .venv
.venv/Scripts/python -m pip install -r tools/requirements.txt
```

On Linux the interpreter is `.venv/bin/python`. CI uses Python 3.14. Below, `python` means that interpreter.

## Meshes

A spec folder holds `pieces.json`: named pieces, each a list of parts. Sizes are metres, Z up. This is the whole of `cube` in `specs/render_fixtures/pieces.json`:

```json
"cube": {"parts": [
 {"t": "box", "m": "stone", "size": [1.0, 1.0, 1.0], "at": [0.0, 0.0, 0.5]}
]}
```

`t` is the part type: `box`, `cyl`, `extrude`, `tube`, `wall`, `roof_slope`, `relief` (rough rock), `repeat`, `dents` (shallow creased dents scattered over a flat sheet, the same ones for the same `seed`), or one of the modelled sets `object`, `creature` and `hand`. `m` is the material name, which the game later matches to a texture. `at`, `rot`, `yaw` and `scale` place the part. `specs/mine/pieces.json` has examples of `box`, `cyl`, `tube`, `relief` and `hand`, and the folders `objects` and `creature` beside it have the other two sets. `dents` works only directly in a piece's `parts`, not inside a `repeat`; `tests/tools/test_interior_kit.py` has an example with all its keys.

```
python -I tools/interior_kit/build_interior.py --spec specs/render_fixtures --out work/example
```

```
marker                           24 tris
cube                             12 tris
floor                            12 tris
3 meshes, 48 tris, 0 rows
```

This writes `meshes/*.glb` and `manifest.json`. If the folder also has `placements.json`, it writes `layout.csv` with the position of each piece in Unreal centimetres. A `normal_maps.json` names the normal map embedded for each material.

The committed meshes under `assets/gen/render_fixtures` hold the same shapes in different bytes, because they were built before the builder began sharing identical vertices. The mine's meshes rebuild byte for byte, and `tests/tools/test_mine_assets.py` checks that.

### Check them

Two parts whose faces lie in the same plane flicker when drawn:

```
python -I tools/coplanar_check/coplanar_check.py specs/render_fixtures/pieces.json
```

```
0 coplanar clashes in 3 pieces
```

The topology check prints one JSON line per mesh, and the gate turns those lines into a pass or a failure:

```
python -I tools/check_mesh/check_mesh.py work/example/meshes/*.glb | python -I tools/mesh_gate/mesh_gate.py
```

```
cube.glb                         12 tris  pole   6  needles   0  nm    0  off-grid    0  ok
floor.glb                        12 tris  pole   6  needles   0  nm    0  off-grid    0  ok
marker.glb                       24 tris  pole   6  needles   0  nm    0  off-grid    0  ok
```

`pole` is the most triangles of one surface that meet at one point: a fan shows up here. `needles` counts triangles fifteen times longer than wide on a face that is itself wider than that, so a plank, a wire or a seam does not count. The limits, and the few meshes allowed past them with the reason, are in `tools/mesh_gate/limits.json`.

Generators keep to them through `tools/meshkit/fill.py`: `cap` closes a round or angular end, `fill` cuts a flat outline into triangles, with inner points where the outline alone leaves needles, and `back` closes the hidden back of a relief. `Mesh.extrude` takes the inner points as `inner`.

To compare the wireframes of two versions of a mesh:

```
python -I tools/mesh_preview/wire_preview.py --before old/meshes --after work/example/meshes --view cube:30:20 --out work/example/wires.png
```

Texture coordinates:

```
python -I tools/uv_check/uv_check.py --summary work/example/meshes/*.glb
```

```
cube.glb                                 prims   1  no-uv   0  outside     12  zero     0  overlap 0.000  ok
floor.glb                                prims   1  no-uv   0  outside     12  zero     0  overlap 0.000  ok
marker.glb                               prims   2  no-uv   0  outside     24  zero     0  overlap 0.000  ok
```

`outside` counts triangles outside the 0 to 1 square. Tiling textures do that on purpose, so it only fails with `--square`.

To look at a mesh without a GPU, draw it to a PNG:

```
python -I tools/mesh_preview/mesh_preview.py --row assets/gen/mine/meshes/generator.glb --textures assets/gen/mine/textures --out work/example/generator.png
```

```
work\example\generator.png
```

## Textures

`psx_bake` turns a set of source maps into one small texture: colour times occlusion and height shading, tinted and reduced to a power of two. Its spec, `psx_bake.json`, names the source of each material, the size and the output folder. The output folder comes from the spec, so these commands write into `assets/gen/`.

The render fixtures use a generated checker, so this pair needs no network:

```
python -I tools/checker_maps/checker_maps.py --spec specs/render_fixtures/checker_maps.json
python -I tools/cc0_textures/psx_bake.py --spec specs/render_fixtures/psx_bake.json
```

```
Checker: work\render_fixtures\src\Checker\Checker_Color.png
checker: Checker -> assets\gen\render_fixtures\textures\checker.png
```

The mine's materials come from CC0 photographs on Poly Haven. The fetcher downloads the maps and records the page, author, licence and SHA-256 in a manifest. `--normals` adds the normal map:

```
python -I tools/cc0_textures/fetch_polyhaven.py --normals --dest work/cc0 --manifest work/fetched.json rock_face_03
```

```
rock_face_03: 5 images, sha256 167fd61a708a
```

For a new game, point `--manifest` at a file under `specs/` and commit it: the credits are built from it. `tools/cc0_textures/fetch_ambientcg.py` does the same for ambientCG.

With every source in `work/cc0`, the bake writes 18 textures and 9 normal maps:

```
python -I tools/cc0_textures/psx_bake.py --spec specs/mine/psx_bake.json
```

```
bone: rusty_metal_02 -> assets\gen\mine\textures\bone.png
brass: rusty_metal_02 -> assets\gen\mine\textures\brass.png
...
hide: rock_face_03 -> assets\gen\mine\normals\hide.png
slate: rock_face_03 -> assets\gen\mine\normals\slate.png
```

Two known problems with the mine's sources:

- `tools/cc0_textures/fetch_missing.py` is meant to fetch everything a spec needs from its manifest. It cannot do so for the mine, because it never asks for normal maps and the mine's checksums include them. It stops with `green_metal_rust: sha256 ... does not match the manifest`. Fetch with `fetch_polyhaven.py` instead: with `--normals` for `green_metal_rust leather_white metal_plate rock_face_03 rocks_ground_02 rough_wood rusty_metal_02 rusty_painted_metal`, and without it for `denim_fabric rough_linen`. All ten then match `specs/mine/cc0_textures.json`.
- The bake reproduces every committed file except `assets/gen/mine/normals/flesh.png`, which comes out different. The cause has not been looked into. Restore it with `git checkout assets/gen/mine/normals/flesh.png` unless you mean to change it, because the meshes of the player's hands embed it.

The pattern in the lamp beam of a new game, `templates/starter/assets/gobos/lamp.png`, is the one the mine computes: `cargo run --release -p tickora-mine --example beam_picture -- FILE` writes it. Places of the starter are drawn and timed by `cargo run --release -p starter-game --example places`.

## Small things held close

`tools/small_things` makes what a player looks at from arm's length: for the starter a key, a note, a lantern, a hanging lamp and an enamel plate. `templates/starter/art/things.json` holds triangles, picture size and sources. The key is a distance field cut into triangles, its rust and bumps painted from two CC0 surfaces; the note is a folded sheet with strokes that are no letters; the lantern is a CC0 model with fewer triangles; the lamp has the bulb of another under a turned shade, whose picture the plate shares. It needs `pymeshlab`. The surfaces and models are listed in `cc0_textures.json` and `cc0_models.json` beside it; fetch both into one folder:

```
python -I tools/cc0_models/fetch_polyhaven_model.py Lantern_01 lightbulb_01 --dest work/things
python -I tools/cc0_textures/fetch_polyhaven.py metal_plate_02 rusty_metal_05 --normals --dest work/things --manifest work/things/polyhaven.json
python -I tools/cc0_textures/fetch_ambientcg.py Paper003 --dest work/things --manifest work/things/ambientcg.json
python -I tools/small_things/small_things.py --spec templates/starter/art/things.json --sources work/things --out templates/starter/assets
```

The mine was made before clear glass was drawn: its bulb is milky glass, white-hot when it is lit, and the chimney of the lantern is painted.

## Sounds

A sound starts as a recording or as a spec. `synth.py` renders a spec made of noise, tones, clicks and CC0 samples:

```
python -I tools/sfx_synth/synth.py --spec specs/audio/synth.json --out work/example/raw
```

```
spawn: 0.40 s -> work\example\raw\spawn.wav
```

Recordings are fetched with their source and checksum recorded, like textures:

```
python -I tools/cc0_audio/fetch_bigsoundbank.py --dest work/audio/bigsoundbank --manifest work/bigsoundbank.json https://bigsoundbank.com/punch-5-s2460.html
```

```
2460 Punch #5: sha256 2c40a361dbaa
```

### Levelling needs Keel

`audio_bake` cuts each sound, folds it to mono, sets its loudness and writes the 16-bit WAV the engine reads. **It does not work without [Keel](https://github.com/fcarvajalbrown/Keel)**, a separate mixing and mastering project whose loudness meter it imports. Keel is not part of this repository and pip does not install it. Clone it and say where it is, with `--keel` or the `KEEL` environment variable:

```
git clone --depth 1 https://github.com/fcarvajalbrown/Keel work/Keel
python -I tools/audio_bake/bake.py --keel work/Keel --only spawn --out work/example/audio
```

```
spawn: 0.400 s, -9.98 -> -18.00 LUFS (-8.02 dB), peak -9.02 dBFS
```

Without either, the tool looks in `C:\Projects\Keel`. When Keel is not where it looks, it stops with `ModuleNotFoundError: No module named 'meters'`. Only `meters.py` is used, and what it needs is already in `tools/requirements.txt`.

`--spec` picks the bake spec (`specs/audio/bake.json` by default), `--root` the folder the paths inside it start from (this repository by default; a game of your own passes its own folder) and `--only` names the sounds to bake. Every sound is set to the spec's `reference_lufs` plus its own `trim_db`; a sound that would clip is an error. A sound may name its own `sample_rate` of 12000, 16000 or 24000: it is levelled at the spec's rate and stored at its own, and the mixer plays it at the right pitch. Building the engine and running its tests does not need Keel, because the baked WAVs are committed.

### Hear it in text

```
python -I tools/audio_listen/listen.py work/example/audio/spawn.wav
```

```
work\example\audio\spawn.wav: 0.4 s, 48000 Hz, 1 ch, PCM_16
  loudness -18.0 LUFS integrated, true peak -9.0 dBTP, short-term range 0.0 dB (10th to 95th percentile)
  overall: steady, warm, low-mid, pitched or tonal; centroid 384 Hz; bands % {'sub': 1, 'low': 21, 'mid': 76, 'presence': 0, 'air': 0}
  tone 445.3 Hz, 18.4 dB above the noise: tonal component
  transients: 0 found over 10.0 dB, loudest 0:
  timeline:
       0.0-   0.0 s   -18.0 LUFS  swing  0.0 dB    205 Hz  steady, dark rumble, pitched or tonal
  looping the whole file: level jump 3.7 dB, spectral jump 21.8 dB at the seam
```

## Credits

The credits file is built from the manifests, so a downloaded asset is credited once its record is in a manifest the credits spec names:

```
python -I tools/credits/build_credits.py --spec specs/mine/credits.json --out work/example/CREDITS.md
```

```
17 entries in 3 sections -> work\example\CREDITS.md
```

## Load them in a game

`tickora-assets` loads a whole folder; its README shows how. Your own files need none of the tools above: put GLB or glTF models in `assets/meshes`, PNG or JPEG pictures in `assets/textures`, and WAV, OGG, MP3 or FLAC sounds in `assets/audio`. [design/own-files.md](design/own-files.md) lists what is read and what is left out.

Then look at the result in the engine. `docs/scenarios.md` covers golden screenshots and audio checks, and `docs/screenshots.md` the camera.

## The art of a new game

A game made with `tickora-new` has its own lists in `art/`, and these tools work on them. Run them from the engine's folder; `drowned-chapel` stands for your game. Meshes come from `art/meshes/pieces.json`:

```
python -I tools/interior_kit/build_interior.py --spec ../drowned-chapel/art/meshes --out ../drowned-chapel/assets
```

Download the photographs of the textures into the game's `work/` folder and bake them:

```
python -I tools/cc0_textures/fetch_polyhaven.py --normals --dest ../drowned-chapel/work/cc0 --manifest ../drowned-chapel/art/cc0_textures.json plastered_stone_wall medieval_blocks_02 monastery_stone_floor weathered_brown_planks rough_linen rusty_metal_04
python -I tools/cc0_textures/psx_bake.py --spec ../drowned-chapel/art/psx_bake.json --root ../drowned-chapel
```

`textures/bundle.png` is the skin of the creature that hangs in `hanging_room`. The creature tools baked it for that mesh, `meshes/moving/bundle.glb`, which is `assets/gen/creatures/hide.glb` unchanged: the light `hide_far.glb` is for a distance, and close by its inner side comes through the skin. This makes the picture small, with no black at the seams:

```
python -I tools/surface_bake/shrink_skin.py assets/gen/creatures/hide_skin.png --size 512 --colours 256 --light 1.6 --out ../drowned-chapel/assets/textures/bundle.png
```

`art/bigsoundbank.json` lists the page of each recording. Download those you use, then level them, which needs Keel:

```
python -I tools/cc0_audio/fetch_bigsoundbank.py --dest ../drowned-chapel/work/bigsoundbank --manifest ../drowned-chapel/art/bigsoundbank.json <page> <page>
python -I tools/audio_bake/bake.py --root ../drowned-chapel --spec ../drowned-chapel/art/bake.json --out ../drowned-chapel/assets/audio
```

Write the credits again after changing a source:

```
python -I tools/credits/build_credits.py --root ../drowned-chapel --spec ../drowned-chapel/art/credits.json --out ../drowned-chapel/assets/CREDITS.md
```

## Test the committed assets

```
python -I -m unittest discover -s tests/tools -p "test_*.py"
```

These tests rebuild the mine's meshes and compare bytes, run the mesh gate on them, and check the credits and sounds. They need neither Keel nor the network. One of them compares `listen.py` with the engine, so it runs cargo and builds `tickora-mcp` if it is not built yet.
