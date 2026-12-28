# tickora-render

Draws Tickora scenes with wgpu, on DX12 or Vulkan, asking only for the wgpu downlevel default limits and the card's own texture size. `Scene3` is a first-person 3D scene of mesh instances, point and spot lights, shadows, textures, surfaces of metal and roughness, hemisphere light, baked light probes, ambient occlusion, fog, fog areas and post processing. `Scene` is a flat top view used for debugging. Frames can be drawn offscreen and read back as an `Image`, or presented to a window surface.

Coordinates follow Unreal: centimetres, X forward, Y right, Z up.

## A headless screenshot

No window opens. A machine with no usable adapter gets an error from `Renderer::new`, and this example stops there.

```rust
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Mesh, MeshInstance, PerspectiveCamera, Renderer, Rotator, Scene3,
    ViewMode,
};

fn main() -> Result<(), String> {
    let renderer = match Renderer::new(AdapterChoice::from_env()?) {
        Ok(renderer) => renderer,
        Err(reason) => {
            println!("skipped: {reason}");
            return Ok(());
        }
    };

    let cube = Arc::new(Mesh::load(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/gen/render_fixtures/meshes/cube.glb"
    )))?);
    let camera = PerspectiveCamera::new([0.0, 0.0, 50.0], Rotator::default(), 90.0)?;
    let scene = Scene3 {
        background: [24, 24, 28, 255],
        ambient: [1.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(cube, [300.0, 0.0, 0.0])],
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: 0,
        camera,
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    };

    let (image, off_screen) = renderer.render3(
        &scene,
        &scene.camera,
        ViewMode::Lit,
        &Display::default(),
        320,
        180,
    )?;

    assert_eq!(off_screen, 0);
    assert_eq!((image.width, image.height), (320, 180));
    assert_ne!(image.pixel(160, 90), image.pixel(2, 2));
    let png = image.to_png()?;
    assert!(png.starts_with(b"\x89PNG"));
    Ok(())
}
```

Set `TICKORA_ADAPTER` to `hardware` or `software` to choose the adapter. A side of a drawn picture is from `MIN_SIZE` to what the card allows, `GraphicsDevice::largest_side`, and a whole picture has at most `MOST_PIXELS`; `surface_size` fits a window into both. `Display::resolution_scale` draws the scene smaller and stretches it, with the overlay at full size. Open one device per process and share it: programs that opened several at once have hung or crashed, and the cause has not been found.

## One device for several renderers and libraries

A `GraphicsDevice` is the card opened once. `Renderer::on_device` makes a renderer on it, and its `instance`, `adapter`, `device` and `queue` can be given to another library that uses wgpu 30. It asks for the downlevel default limits, with textures as large as the card allows, so a window and its picture can be 3840 pixels wide and more. `MAX_SIZE` is the largest side of a picture on a surface.

`OffscreenSurface::view` lets another shader on the same device read the picture. `Renderer::submit3` draws like `draw3` but does not wait for the card. Work submitted to the same queue afterwards sees the finished picture. Nothing in `submit3` holds back a caller that draws faster than the card, so something else has to, such as presenting a window. Its last argument is an optional `Ground`, a grid with axes at height 0 that meshes hide, for tools. On a software adapter it does wait: with two renderers in flight, WARP drew the first with the uniforms of the second.

A scene can hold more meshes than fit in one buffer of the card. Each mesh is there once, however often it is placed, and only its place is sent when it moves. After 2 frames in use it stays on the card, up to 512 MB, until the game drops it; the others, such as a posed `SkinnedMesh`, are sent each frame, up to 1,024 MB. Beyond that the call returns an error and draws nothing.

```rust
use tickora_render::{
    AdapterChoice, Display, GraphicsDevice, PerspectiveCamera, Renderer, Rotator, Scene3, ViewMode,
};

fn main() -> Result<(), String> {
    let graphics = match GraphicsDevice::new(AdapterChoice::from_env()?) {
        Ok(graphics) => graphics,
        Err(reason) => {
            println!("skipped: {reason}");
            return Ok(());
        }
    };
    let renderer = Renderer::on_device(&graphics);
    let mut picture = renderer.offscreen(320, 180)?;
    let scene = Scene3::new(PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0)?);
    renderer.submit3(
        &mut picture,
        &scene,
        &scene.camera,
        ViewMode::Lit,
        &Display::default(),
        None,
    )?;
    assert_eq!(picture.view().texture().width(), 320);
    Ok(())
}
```

## Fog areas

A `FogArea` is fog inside an axis aligned box, after HPL3's fog areas: it grows with the distance a view ray travels inside the box, from `start` to `end`, up to `density`. `show_backside_inside` and `show_backside_outside` say whether what lies beyond the box stays clear, seen from inside and from outside. A scene holds up to `MAX_FOG_AREAS` active ones, and an empty `Scene3::fog_areas` switches the effect off with no cost.

```rust
use tickora_render::FogArea;

let cellar = FogArea {
    density: 0.8,
    end: 900.0,
    color: [0.03, 0.038, 0.035],
    ..FogArea::new([930.0, -350.0, 0.0], [1_700.0, 350.0, 300.0])
};
let halfway = cellar.amount([930.0, 0.0, 150.0], [1.0, 0.0, 0.0], 450.0);
assert!((halfway - 0.4).abs() < 1e-6);
```

Exposure areas live in `tickora_core::area`; copy the state's exposure and white point into the scene each frame. `cargo run --release -p tickora-render --example air_areas` draws both in a small building, and `--cost 2000` times the pass.

## Lamp boxes

Only `MAX_SHADOW_SPOTS` lamps cast shadows; any other shines through walls. `kept_in` on a `PointLight` or `SpotLight` holds a `LampBox` its light cannot leave, neither on surfaces nor in the haze nor in a bake. The light fades out over `fade` centimetres inside the sides of the box. The shaders of boxes take seconds to build: set `lamp_boxes_ahead` on the scene given to `preload_window` when a box comes later, and add the `needs()` of a scene of each later level to `levels_ahead`, with a box or without: layers, stains, depth in walls, contact shadows and another shadow bias have shaders of their own too. At most 16 lamps of a kind may be in a scene, also when the boxes of some are out of view.

```rust
use tickora_render::LampBox;

let room = LampBox::between([0.0, 0.0, -10.0], [600.0, 400.0, 310.0]);
assert_eq!(room.share([300.0, 200.0, 150.0]), 1.0);
assert_eq!(room.share([601.0, 200.0, 150.0]), 0.0);
```

A lamp whose box is out of view is left out of the picture. A scene without a box draws as if there were none. `cargo run --release -p tickora-render --example lamp_box` draws two rooms without a box, with a hard edge and with a soft one, and `--cost 600` times it.

## Hemisphere light and probes

`Scene3::indirect` holds light that comes from every side. A `Hemisphere` blends a ground and a sky colour by where a surface faces, as HPL3 does. A `Probe` is a box with baked bounced light, and boxes that overlap blend. A frame holds up to `MAX_PROBES`, and `indirect.enabled = false` switches everything off, with the same picture as a scene without it.

`bake` traces the bounced light on the processor and `ProbeField` reads and writes it as a file. The same scene gives the same bytes on Windows and Linux. A file can hold several named sets of light for the same boxes, each with its own level, so a game can fade the light of its lamps.

Bake the static part of a scene once, keep the file, and give each frame the probes it needs:

```rust
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tickora_render::{
    Bake, Mesh, MeshInstance, PerspectiveCamera, ProbeBox, ProbeField, ProbeSet, Rotator, Scene3,
    SpotLight, bake,
};

fn main() -> Result<(), String> {
    let cube = Arc::new(Mesh::load(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/gen/render_fixtures/meshes/cube.glb"
    )))?);
    let mut scene = Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(cube, [0.0, 0.0, 0.0])],
        lights: Vec::new(),
        spots: vec![SpotLight::new([0.0, 0.0, 300.0], Rotator::new(-90.0, 0.0, 0.0))],
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new([-200.0, 0.0, 150.0], Rotator::default(), 90.0)?,
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    };

    let boxes = vec![ProbeBox::new([0.0, 0.0, 150.0], [178.0, 178.0, 178.0], 28.0)];
    let settings = Bake::default();
    let hash = bake::input_hash(&scene, &boxes, settings)?;
    let lamps = ProbeSet {
        name: "lamps".to_string(),
        lights: bake::bake(&scene, &boxes, settings)?,
    };
    let file = ProbeField::new(hash, boxes, vec![lamps])?.write();

    let field = ProbeField::read(&file)?;
    assert_eq!(field.input_hash(), hash);
    scene.indirect.probes = (0..field.len())
        .map(|index| field.probe(index, &[("lamps", 0.5)]))
        .collect::<Result<_, _>>()?;

    let up = [0.0, 0.0, 1.0];
    let down = [0.0, 0.0, -1.0];
    let above = [0.0, 0.0, 150.0];
    assert!(scene.indirect.light_at(above, down)[0] > scene.indirect.light_at(above, up)[0]);
    Ok(())
}
```

`0.5` is the level of the set: the lamps at half power. Compare `field.input_hash()` with a new `bake::input_hash` in a test, so that a changed level without a new bake fails.

What goes into the bake:

- Only what stands still. Leave out doors, movable props, the player and creatures; the probes light them anyway.
- No lamp mesh around a point light. It would block its own light. A spot ignores what is nearer than its near plane.
- No spot with a gobo: `bake` returns an error for it.
- No probe inside something: `bake` returns an error that names it. Move the point with `ProbeBox::probe_offset`.

How to lay out the boxes:

- End each box inside the wall. One that reaches the room behind it leaks light.
- Lay boxes side by side with a small overlap, and make the bevel as wide as the overlap or narrower. Every box over a pixel costs time.
- Make the bevel at most twice as wide as the part of the box inside the wall. A wider one lets the hemisphere show through in corners.
- `MAX_PROBES` is a limit per frame, not per file. In a larger level, send the boxes near the camera.

`cargo run --release -p tickora-render --example bounced_light` bakes a lit room beside a dark one and draws both without and with probes. `--cost 1500` times the shading and `--bake-time 15` the bake.

## Ambient occlusion

`Scene3::ssao` darkens corners and the places where things touch, after HPL3's screen-space ambient occlusion. `strength` 0, the default, switches it off and costs nothing. 1 is HPL3's formula, a soft effect, and up to 4 is allowed. `radius` is how far a surface looks for others, in centimetres.

It dims `ambient` and `indirect`. A lamp keeps its light in corners unless its `affected_by_ssao` is true; set that on weak lamps without shadows that only fill a room.

```rust
use tickora_render::{PerspectiveCamera, Rotator, Scene3, Ssao};

fn main() -> Result<(), String> {
    let camera = PerspectiveCamera::new([0.0, 0.0, 165.0], Rotator::default(), 85.0)?;
    let scene = Scene3 {
        ssao: Ssao {
            strength: 1.0,
            ..Ssao::default()
        },
        ..Scene3::new(camera)
    };
    assert_eq!(scene.ssao.radius, 150.0);
    assert!(scene.ssao.active() && !Scene3::new(camera).ssao.active());
    Ok(())
}
```

The same scene always gives the same picture, because no earlier frame is used. The first frame that needs it builds its shaders, which takes a second or more. Call `preload_window` once with any scene that has it on, or that wait comes in the middle of the game. It builds the shaders for scenes with and without indirect light.

`cargo run --release -p tickora-render --example soft_corners` draws a room without it, at strength 1 and at 3. `--cost 1000` times it: about 0.7 ms at 1920 by 1080 on an RTX 3060.
